//! Observational laws for the concrete free-term and handler abstractions.
//!
//! Function-valued continuations have no useful structural equality. These
//! tests compare the complete finite effect/response trace and final result
//! under deterministic scripts instead.

use std::sync::Arc;

use neume_effect::{
    Chain, Effect, EffectFamily, Handler, HandlerError, NeverHandler, ScriptedHandler,
    ScriptedResponse, Term, TermObservation, observe,
};
use panproto_gat::ModelValue;
use proptest::prelude::*;

#[derive(Clone, Debug)]
struct Step {
    effect: Effect,
    response: i64,
}

#[derive(Clone, Debug)]
struct Program {
    initial: i64,
    steps: Vec<Step>,
}

#[derive(Clone, Debug)]
struct Continuation {
    scale: i64,
    bias: i64,
    steps: Vec<Step>,
}

fn family(index: u8) -> EffectFamily {
    EffectFamily::all()[usize::from(index) % EffectFamily::all().len()]
}

fn steps(values: &[(u8, i16, i16)]) -> Vec<Step> {
    values
        .iter()
        .enumerate()
        .map(|(index, (family_index, argument, response))| Step {
            effect: Effect::new(
                family(*family_index),
                format!("law_step_{index}"),
                ModelValue::Int(i64::from(*argument)),
            ),
            response: i64::from(*response),
        })
        .collect()
}

fn scripted(steps: &[Step]) -> Vec<ScriptedResponse> {
    steps
        .iter()
        .map(|step| ScriptedResponse::success(step.effect.clone(), ModelValue::Int(step.response)))
        .collect()
}

fn append_script(target: &mut Vec<ScriptedResponse>, steps: &[Step]) {
    target.extend(scripted(steps));
}

fn term_from_steps(steps: Arc<Vec<Step>>, index: usize, accumulator: i64) -> Term<i64> {
    let Some(step) = steps.get(index).cloned() else {
        return Term::pure_value(accumulator);
    };
    Term::request(step.effect, move |response| {
        let ModelValue::Int(value) = response else {
            panic!("law script returned a non-integer response");
        };
        term_from_steps(steps, index + 1, accumulator + value)
    })
}

fn program_term(program: &Program) -> Term<i64> {
    term_from_steps(Arc::new(program.steps.clone()), 0, program.initial)
}

fn continuation_term(continuation: &Continuation, input: i64) -> Term<i64> {
    term_from_steps(
        Arc::new(continuation.steps.clone()),
        0,
        input * continuation.scale + continuation.bias,
    )
}

fn run_scripted(term: Term<i64>, script: Vec<ScriptedResponse>) -> TermObservation<i64> {
    let mut handler = ScriptedHandler::new(script);
    let observation = observe(term, &mut handler);
    assert!(
        handler.is_complete(),
        "law fixture left {} scripted responses unused",
        handler.remaining()
    );
    observation
}

fn program_strategy() -> impl Strategy<Value = Program> {
    (
        -32_i16..=32,
        prop::collection::vec((0_u8..9, -32_i16..=32, -32_i16..=32), 0..8),
    )
        .prop_map(|(initial, values)| Program {
            initial: i64::from(initial),
            steps: steps(&values),
        })
}

fn continuation_strategy() -> impl Strategy<Value = Continuation> {
    (
        -2_i16..=2,
        -32_i16..=32,
        prop::collection::vec((0_u8..9, -32_i16..=32, -32_i16..=32), 0..6),
    )
        .prop_map(|(scale, bias, values)| Continuation {
            scale: i64::from(scale),
            bias: i64::from(bias),
            steps: steps(&values),
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn left_identity_is_observable_over_bounded_multi_effect_continuations(
        value in -64_i16..=64,
        continuation in continuation_strategy(),
    ) {
        let value = i64::from(value);
        let left_continuation = continuation.clone();
        let left = Term::pure_value(value)
            .bind(move |input| continuation_term(&left_continuation, input));
        let right = continuation_term(&continuation, value);
        let script = scripted(&continuation.steps);

        prop_assert_eq!(
            run_scripted(left, script.clone()),
            run_scripted(right, script),
        );
    }

    #[test]
    fn right_identity_is_observable_over_bounded_multi_effect_terms(
        program in program_strategy(),
    ) {
        let left = program_term(&program).bind(Term::pure_value);
        let right = program_term(&program);
        let script = scripted(&program.steps);

        prop_assert_eq!(
            run_scripted(left, script.clone()),
            run_scripted(right, script),
        );
    }

    #[test]
    fn associativity_is_observable_over_bounded_terms_and_continuations(
        program in program_strategy(),
        first in continuation_strategy(),
        second in continuation_strategy(),
    ) {
        let first_left = first.clone();
        let second_left = second.clone();
        let left = program_term(&program)
            .bind(move |value| continuation_term(&first_left, value))
            .bind(move |value| continuation_term(&second_left, value));

        let first_right = first.clone();
        let second_right = second.clone();
        let right = program_term(&program).bind(move |value| {
            let second_nested = second_right.clone();
            continuation_term(&first_right, value)
                .bind(move |next| continuation_term(&second_nested, next))
        });

        let mut script = scripted(&program.steps);
        append_script(&mut script, &first.steps);
        append_script(&mut script, &second.steps);

        prop_assert_eq!(
            run_scripted(left, script.clone()),
            run_scripted(right, script),
        );
    }
}

#[derive(Clone, Copy, Debug)]
enum Owner {
    First,
    Second,
    Third,
    Nobody,
    FirstFails,
    SecondFails,
}

fn owner(index: u8) -> Owner {
    match index % 6 {
        0 => Owner::First,
        1 => Owner::Second,
        2 => Owner::Third,
        3 => Owner::Nobody,
        4 => Owner::FirstFails,
        _ => Owner::SecondFails,
    }
}

fn handler_effect(index: usize) -> Effect {
    Effect::new(
        family(index as u8),
        format!("handler_step_{index}"),
        ModelValue::Int(index as i64),
    )
}

fn handler_term(count: usize) -> Term<i64> {
    fn build(index: usize, count: usize, accumulator: i64) -> Term<i64> {
        if index == count {
            return Term::pure_value(accumulator);
        }
        Term::request(handler_effect(index), move |response| {
            let ModelValue::Int(value) = response else {
                panic!("handler law script returned a non-integer response");
            };
            build(index + 1, count, accumulator + value)
        })
    }
    build(0, count, 0)
}

fn response_for(effect: Effect, owner: Owner) -> ScriptedResponse {
    match owner {
        Owner::FirstFails | Owner::SecondFails => {
            ScriptedResponse::failed(effect, "scripted handler failure")
        }
        _ => {
            let ModelValue::Int(index) = effect.args else {
                unreachable!("handler fixture effects always carry integers");
            };
            ScriptedResponse::success(effect, ModelValue::Int(index + 10))
        }
    }
}

fn partitioned_scripts(
    owners: &[Owner],
) -> (
    Vec<ScriptedResponse>,
    Vec<ScriptedResponse>,
    Vec<ScriptedResponse>,
) {
    let mut first = Vec::new();
    let mut second = Vec::new();
    let mut third = Vec::new();
    for (index, owner) in owners.iter().copied().enumerate() {
        let effect = handler_effect(index);
        match owner {
            Owner::First | Owner::FirstFails => first.push(response_for(effect, owner)),
            Owner::Second | Owner::SecondFails => second.push(response_for(effect, owner)),
            Owner::Third => third.push(response_for(effect, owner)),
            Owner::Nobody => {}
        }
    }
    (first, second, third)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn handler_chain_is_observably_associative_over_bounded_fallback_programs(
        owner_indices in prop::collection::vec(0_u8..6, 0..12),
    ) {
        let owners = owner_indices.iter().copied().map(owner).collect::<Vec<_>>();
        let (first, second, third) = partitioned_scripts(&owners);

        let mut left = Chain::new(
            Chain::new(
                ScriptedHandler::new(first.clone()),
                ScriptedHandler::new(second.clone()),
            ),
            ScriptedHandler::new(third.clone()),
        );
        let mut right = Chain::new(
            ScriptedHandler::new(first),
            Chain::new(
                ScriptedHandler::new(second),
                ScriptedHandler::new(third),
            ),
        );

        prop_assert_eq!(
            observe(handler_term(owners.len()), &mut left),
            observe(handler_term(owners.len()), &mut right),
        );
    }

    #[test]
    fn never_handler_is_observable_two_sided_identity(
        owner_indices in prop::collection::vec(0_u8..3, 0..12),
    ) {
        let owners = owner_indices
            .iter()
            .copied()
            .map(|index| match index {
                0 => Owner::First,
                1 => Owner::FirstFails,
                _ => Owner::Nobody,
            })
            .collect::<Vec<_>>();
        let (script, _, _) = partitioned_scripts(&owners);

        let mut plain = ScriptedHandler::new(script.clone());
        let mut left_identity = Chain::new(NeverHandler, ScriptedHandler::new(script.clone()));
        let mut right_identity = Chain::new(ScriptedHandler::new(script), NeverHandler);

        let expected = observe(handler_term(owners.len()), &mut plain);
        prop_assert_eq!(
            &observe(handler_term(owners.len()), &mut left_identity),
            &expected,
        );
        prop_assert_eq!(
            &observe(handler_term(owners.len()), &mut right_identity),
            &expected,
        );
    }
}

#[test]
fn left_bias_uses_first_success_and_leaves_fallback_untouched() {
    let effect = handler_effect(0);
    let mut chain = Chain::new(
        ScriptedHandler::new(vec![ScriptedResponse::success(
            effect.clone(),
            ModelValue::Int(11),
        )]),
        ScriptedHandler::new(vec![ScriptedResponse::success(
            effect.clone(),
            ModelValue::Int(99),
        )]),
    );

    assert_eq!(chain.handle(&effect), Ok(ModelValue::Int(11)));
    assert_eq!(chain.first.position(), 1);
    assert_eq!(chain.second.position(), 0);
}

#[test]
fn unhandled_falls_through_but_failure_is_terminal_and_observable() {
    let effect = handler_effect(0);
    let fallback = ScriptedResponse::success(effect.clone(), ModelValue::Int(17));

    let mut fallthrough = Chain::new(
        ScriptedHandler::new(vec![ScriptedResponse::unhandled(effect.clone())]),
        ScriptedHandler::new(vec![fallback.clone()]),
    );
    assert_eq!(fallthrough.handle(&effect), Ok(ModelValue::Int(17)));
    assert_eq!(fallthrough.first.position(), 1);
    assert_eq!(fallthrough.second.position(), 1);

    let mut terminal = Chain::new(
        ScriptedHandler::new(vec![ScriptedResponse::failed(
            effect.clone(),
            "owned but malformed",
        )]),
        ScriptedHandler::new(vec![fallback]),
    );
    assert!(matches!(
        terminal.handle(&effect),
        Err(HandlerError::Failed { ref reason, .. }) if reason == "owned but malformed"
    ));
    assert_eq!(terminal.first.position(), 1);
    assert_eq!(terminal.second.position(), 0);
}

#[test]
fn observation_records_the_terminal_failed_response() {
    let effect = handler_effect(0);
    let mut handler = ScriptedHandler::new(vec![ScriptedResponse::failed(effect.clone(), "stop")]);

    let observation = observe(handler_term(1), &mut handler);
    assert_eq!(observation.trace.len(), 1);
    assert_eq!(observation.trace[0].effect, effect);
    assert!(matches!(
        observation.trace[0].response,
        Err(HandlerError::Failed { ref reason, .. }) if reason == "stop"
    ));
    assert!(matches!(
        observation.result,
        Err(HandlerError::Failed { ref reason, .. }) if reason == "stop"
    ));
}
