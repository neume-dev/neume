//! Deterministic, bounded component payload encoding.

use neume_core::{MidiEvent, Pattern};
use neume_pattern_transform::{PatternTransformArg, PatternTransformContext};

use crate::{ExtError, GeneratorStep, HostLimits};

const APPLY_MAGIC: &[u8; 4] = b"NEX1";
const UNFOLD_MAGIC: &[u8; 4] = b"NEU1";
const STEP_MAGIC: &[u8; 4] = b"NES1";

pub(crate) fn encode_apply(
    name: &str,
    pattern: &Pattern<MidiEvent>,
    args: &[PatternTransformArg],
    context: &PatternTransformContext,
    limits: &HostLimits,
) -> Result<Vec<u8>, ExtError> {
    check_len("input events", pattern.len(), limits.max_events)?;
    check_len("transform arguments", args.len(), limits.max_args)?;
    let mut writer = Writer::new(limits.max_call_bytes);
    writer.bytes(APPLY_MAGIC)?;
    writer.string(name)?;
    writer.u32(len_u32(args.len(), "transform arguments")?)?;
    for argument in args {
        write_arg(&mut writer, argument, 0, limits)?;
    }
    writer.i64(context.span)?;
    writer.i64(context.bar_ticks())?;
    writer.u32(context.ppq)?;
    writer.u8(context.channel)?;
    writer.string(&context.voice_name)?;
    writer.u64(context.stochastic_seed(name, None))?;
    writer.u8(u8::from(context.seed_override.is_some()))?;
    writer.string(
        context
            .harmonic_context
            .as_ref()
            .map_or("", |harmonic| harmonic.name()),
    )?;
    writer.string(&pattern.name)?;
    writer.u32(len_u32(pattern.len(), "input events")?)?;
    for event in pattern.events() {
        write_event(&mut writer, event)?;
    }
    Ok(writer.finish())
}

pub(crate) fn decode_apply(
    bytes: &[u8],
    expected_name: &str,
    limits: &HostLimits,
) -> Result<(Pattern<MidiEvent>, i64), ExtError> {
    let mut reader = Reader::new(bytes, limits.max_call_bytes)?;
    reader.magic(*APPLY_MAGIC)?;
    let name = reader.string()?;
    if name != expected_name {
        return Err(ExtError::Abi(format!(
            "guest changed transform name from `{expected_name}` to `{name}`"
        )));
    }
    let argument_count = reader.count("transform arguments", limits.max_args)?;
    for _ in 0..argument_count {
        skip_arg(&mut reader, 0, limits)?;
    }
    let span = reader.i64()?;
    if span < 0 {
        return Err(ExtError::Abi("guest returned a negative span".to_owned()));
    }
    let _bar_ticks = reader.i64()?;
    let _ppq = reader.u32()?;
    let channel = reader.u8()?;
    if channel > 15 {
        return Err(ExtError::Abi(
            "guest returned an invalid context channel".to_owned(),
        ));
    }
    let _voice = reader.string()?;
    let _seed = reader.u64()?;
    if reader.u8()? > 1 {
        return Err(ExtError::Abi(
            "guest returned an invalid optional-seed flag".to_owned(),
        ));
    }
    let _harmony = reader.string()?;
    let pattern_name = reader.string()?;
    let event_count = reader.count("output events", limits.max_events)?;
    let mut events = Vec::with_capacity(event_count);
    for _ in 0..event_count {
        events.push(read_event(&mut reader)?);
    }
    reader.finish()?;
    Ok((Pattern::from_events(events, pattern_name), span))
}

pub(crate) fn encode_unfold(
    state: &[u8],
    from_tick: i64,
    until_tick: i64,
    limits: &HostLimits,
) -> Result<Vec<u8>, ExtError> {
    if state.len() > limits.max_state_bytes {
        return Err(ExtError::Limit(format!(
            "generator state has {} bytes; limit is {}",
            state.len(),
            limits.max_state_bytes
        )));
    }
    if until_tick <= from_tick {
        return Err(ExtError::Abi(
            "generator window must make positive progress".to_owned(),
        ));
    }
    let mut writer = Writer::new(limits.max_call_bytes);
    writer.bytes(UNFOLD_MAGIC)?;
    writer.sized_bytes(state)?;
    writer.i64(from_tick)?;
    writer.i64(until_tick)?;
    Ok(writer.finish())
}

pub(crate) fn decode_step(
    bytes: &[u8],
    from_tick: i64,
    until_tick: i64,
    limits: &HostLimits,
) -> Result<GeneratorStep, ExtError> {
    let mut reader = Reader::new(bytes, limits.max_call_bytes)?;
    reader.magic(*STEP_MAGIC)?;
    let step_ticks = reader.i64()?;
    if step_ticks <= 0 || step_ticks > until_tick - from_tick {
        return Err(ExtError::Abi(format!(
            "guest step_ticks {step_ticks} is outside 1..={}",
            until_tick - from_tick
        )));
    }
    let next_state = reader.sized_bytes(limits.max_state_bytes)?.to_vec();
    let event_count = reader.count("generator events", limits.max_events)?;
    let mut events = Vec::with_capacity(event_count);
    for _ in 0..event_count {
        let event = read_event(&mut reader)?;
        if event.start_tick() < from_tick || event.start_tick() >= until_tick {
            return Err(ExtError::Abi(format!(
                "generator event at {} is outside [{from_tick}, {until_tick})",
                event.start_tick()
            )));
        }
        events.push(event);
    }
    reader.finish()?;
    Ok(GeneratorStep {
        events,
        next_state,
        step_ticks,
    })
}

fn write_arg(
    writer: &mut Writer,
    argument: &PatternTransformArg,
    depth: usize,
    limits: &HostLimits,
) -> Result<(), ExtError> {
    if depth > limits.max_arg_depth {
        return Err(ExtError::Limit(format!(
            "transform argument nesting exceeds {}",
            limits.max_arg_depth
        )));
    }
    match argument {
        PatternTransformArg::Int(value) => {
            writer.u8(0)?;
            writer.i32(*value)
        }
        PatternTransformArg::UInt(value) => {
            writer.u8(1)?;
            writer.u32(*value)
        }
        PatternTransformArg::Float(value) => {
            writer.u8(2)?;
            writer.u64(value.to_bits())
        }
        PatternTransformArg::Str(value) => {
            writer.u8(3)?;
            writer.string(value)
        }
        PatternTransformArg::Expr(value) => {
            writer.u8(4)?;
            writer.string(value)
        }
        PatternTransformArg::Symbol(value) => {
            writer.u8(5)?;
            writer.string(value)
        }
        PatternTransformArg::List(values) | PatternTransformArg::Tuple(values) => {
            writer.u8(if matches!(argument, PatternTransformArg::List(_)) {
                6
            } else {
                7
            })?;
            check_len("nested transform arguments", values.len(), limits.max_args)?;
            writer.u32(len_u32(values.len(), "nested transform arguments")?)?;
            for value in values {
                write_arg(writer, value, depth + 1, limits)?;
            }
            Ok(())
        }
    }
}

fn skip_arg(reader: &mut Reader<'_>, depth: usize, limits: &HostLimits) -> Result<(), ExtError> {
    if depth > limits.max_arg_depth {
        return Err(ExtError::Abi(
            "guest returned excessively nested arguments".to_owned(),
        ));
    }
    match reader.u8()? {
        0 => {
            reader.i32()?;
        }
        1 => {
            reader.u32()?;
        }
        2 => {
            reader.u64()?;
        }
        3..=5 => {
            reader.string()?;
        }
        6 | 7 => {
            let count = reader.count("nested transform arguments", limits.max_args)?;
            for _ in 0..count {
                skip_arg(reader, depth + 1, limits)?;
            }
        }
        tag => {
            return Err(ExtError::Abi(format!(
                "unknown PatternTransformArg tag {tag}"
            )));
        }
    }
    Ok(())
}

fn write_event(writer: &mut Writer, event: &MidiEvent) -> Result<(), ExtError> {
    writer.i64(event.start_tick())?;
    writer.i64(event.duration_ticks())?;
    writer.u8(event.pitch())?;
    writer.u8(event.velocity())?;
    writer.u8(event.channel())
}

fn read_event(reader: &mut Reader<'_>) -> Result<MidiEvent, ExtError> {
    MidiEvent::new(
        reader.i64()?,
        reader.i64()?,
        reader.u8()?,
        reader.u8()?,
        reader.u8()?,
    )
    .map_err(|error| ExtError::Abi(format!("guest returned invalid MIDI event: {error}")))
}

fn len_u32(length: usize, what: &str) -> Result<u32, ExtError> {
    u32::try_from(length).map_err(|_| ExtError::Limit(format!("{what} length exceeds u32")))
}

fn check_len(what: &str, actual: usize, maximum: usize) -> Result<(), ExtError> {
    if actual > maximum {
        Err(ExtError::Limit(format!(
            "{what} count {actual} exceeds limit {maximum}"
        )))
    } else {
        Ok(())
    }
}

struct Writer {
    bytes: Vec<u8>,
    maximum: usize,
}

impl Writer {
    fn new(maximum: usize) -> Self {
        Self {
            bytes: Vec::new(),
            maximum,
        }
    }

    fn reserve(&self, additional: usize) -> Result<(), ExtError> {
        if self.bytes.len().saturating_add(additional) > self.maximum {
            Err(ExtError::Limit(format!(
                "ABI payload exceeds {} bytes",
                self.maximum
            )))
        } else {
            Ok(())
        }
    }

    fn bytes(&mut self, bytes: &[u8]) -> Result<(), ExtError> {
        self.reserve(bytes.len())?;
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }

    fn sized_bytes(&mut self, bytes: &[u8]) -> Result<(), ExtError> {
        self.u32(len_u32(bytes.len(), "byte string")?)?;
        self.bytes(bytes)
    }

    fn string(&mut self, value: &str) -> Result<(), ExtError> {
        self.sized_bytes(value.as_bytes())
    }

    fn u8(&mut self, value: u8) -> Result<(), ExtError> {
        self.bytes(&[value])
    }

    fn i32(&mut self, value: i32) -> Result<(), ExtError> {
        self.bytes(&value.to_le_bytes())
    }

    fn u32(&mut self, value: u32) -> Result<(), ExtError> {
        self.bytes(&value.to_le_bytes())
    }

    fn i64(&mut self, value: i64) -> Result<(), ExtError> {
        self.bytes(&value.to_le_bytes())
    }

    fn u64(&mut self, value: u64) -> Result<(), ExtError> {
        self.bytes(&value.to_le_bytes())
    }

    fn finish(self) -> Vec<u8> {
        self.bytes
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    cursor: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8], maximum: usize) -> Result<Self, ExtError> {
        if bytes.len() > maximum {
            return Err(ExtError::Limit(format!(
                "guest payload has {} bytes; limit is {maximum}",
                bytes.len()
            )));
        }
        Ok(Self { bytes, cursor: 0 })
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], ExtError> {
        let end = self
            .cursor
            .checked_add(length)
            .ok_or_else(|| ExtError::Abi("payload offset overflow".to_owned()))?;
        let slice = self
            .bytes
            .get(self.cursor..end)
            .ok_or_else(|| ExtError::Abi("truncated component payload".to_owned()))?;
        self.cursor = end;
        Ok(slice)
    }

    fn magic(&mut self, expected: [u8; 4]) -> Result<(), ExtError> {
        if self.take(4)? == expected {
            Ok(())
        } else {
            Err(ExtError::Abi("invalid component payload magic".to_owned()))
        }
    }

    fn sized_bytes(&mut self, maximum: usize) -> Result<&'a [u8], ExtError> {
        let length = usize::try_from(self.u32()?)
            .map_err(|_| ExtError::Abi("payload length does not fit usize".to_owned()))?;
        if length > maximum {
            return Err(ExtError::Limit(format!(
                "byte string has {length} bytes; limit is {maximum}"
            )));
        }
        self.take(length)
    }

    fn string(&mut self) -> Result<&'a str, ExtError> {
        std::str::from_utf8(self.sized_bytes(65_536)?)
            .map_err(|_| ExtError::Abi("component returned invalid UTF-8".to_owned()))
    }

    fn count(&mut self, what: &str, maximum: usize) -> Result<usize, ExtError> {
        let count = usize::try_from(self.u32()?)
            .map_err(|_| ExtError::Abi(format!("{what} count does not fit usize")))?;
        check_len(what, count, maximum)?;
        Ok(count)
    }

    fn u8(&mut self) -> Result<u8, ExtError> {
        Ok(self.take(1)?[0])
    }

    fn i32(&mut self) -> Result<i32, ExtError> {
        Ok(i32::from_le_bytes(
            self.take(4)?.try_into().expect("length"),
        ))
    }

    fn u32(&mut self) -> Result<u32, ExtError> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("length"),
        ))
    }

    fn i64(&mut self) -> Result<i64, ExtError> {
        Ok(i64::from_le_bytes(
            self.take(8)?.try_into().expect("length"),
        ))
    }

    fn u64(&mut self) -> Result<u64, ExtError> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("length"),
        ))
    }

    fn finish(self) -> Result<(), ExtError> {
        if self.cursor == self.bytes.len() {
            Ok(())
        } else {
            Err(ExtError::Abi(format!(
                "component payload has {} trailing bytes",
                self.bytes.len() - self.cursor
            )))
        }
    }
}
