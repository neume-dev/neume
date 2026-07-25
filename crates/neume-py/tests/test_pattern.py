import numpy as np

import neume


def pattern():
    return neume.Pattern.from_events(
        [
            neume.Event(0, 120, 60, 90, 0),
            (240, 120, 64, 100, 1),
        ],
        "fixture",
    )


def rows(value):
    return [tuple(event) for event in value]


def test_event_records_and_numpy_view_round_trip():
    value = pattern()
    assert len(value) == 2
    assert rows(value) == [(0, 120, 60, 90, 0), (240, 120, 64, 100, 1)]
    assert type(next(iter(value)))._fields == (
        "start_tick",
        "duration_ticks",
        "pitch",
        "velocity",
        "channel",
    )

    array = value.events()
    assert isinstance(array, np.ndarray)
    assert array.dtype.names == (
        "start_tick",
        "duration_ticks",
        "pitch",
        "velocity",
        "channel",
    )
    assert array["pitch"].tolist() == [60, 64]


def test_pattern_operators_are_immutable_and_transparent():
    value = pattern()
    shifted = value >> 480
    merged = value | shifted
    repeated = value * (2, 480)

    assert rows(value) == [(0, 120, 60, 90, 0), (240, 120, 64, 100, 1)]
    assert [event.start_tick for event in shifted] == [480, 720]
    assert [event.start_tick for event in merged] == [0, 240, 480, 720]
    assert [event.start_tick for event in repeated] == [0, 240, 480, 720]


def test_map_filter_transpose_and_strip():
    value = pattern()
    mapped = value.map(lambda event: event._replace(velocity=event.velocity + 1))
    filtered = value.filter(lambda event: event.velocity >= 100)

    assert [event.velocity for event in mapped] == [91, 101]
    assert [event.pitch for event in value.transpose(12)] == [72, 76]
    assert rows(filtered) == [(240, 120, 64, 100, 1)]
    assert rows(value.strip(200, 300)) == [(0, 120, 60, 90, 0)]
