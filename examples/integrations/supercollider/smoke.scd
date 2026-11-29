// Test observer loaded only by smoke.py. The normal adapter owns the graph.
(
var adapterPath = thisProcess.nowExecutingPath.dirname +/+ "adapter/neume-supercollider.scd";
var level = 0.0;
var gates = IdentityDictionary.new;
var meter = SynthDef(\neumeSmokeMeter, {
    var signal = In.ar(0, 2);
    SendReply.kr(Impulse.kr(20), '/neume/smoke/level', Amplitude.kr(signal));
});

thisProcess.interpreter.executeFile(adapterPath);

~neume[\voices].keysValuesDo({ |name, voice|
    OSCdef(("smoke_" ++ name).asSymbol, { |message|
        if(message[1] > 0, { gates[name] = (gates[name] ? 0) + 1 });
    }, voice[\oscPath], recvPort: ~neume[\languagePort]);
});

OSCdef(\smokeLevel, { |message|
    level = max(level, max(message[3], message[4]));
}, '/neume/smoke/level', ~neume[\server].addr);

OSCdef(\smokeCommand, { |message|
    switch(message[1].asString,
        "stop", { ~neume[\stop].value },
        "controls", {
            ~neume[\bpm].value(114);
            ~neume[\cutoff].value(2400);
            ~neume[\pan].value(-0.35);
        },
        "measure", {
            Routine({
                var node;
                meter.send(~neume[\server]);
                ~neume[\server].sync;
                node = Synth.tail(Group.basicNew(~neume[\server], ~neume[\groupID]), meter.name);
                gates.clear;
                level = 0.0;
                ~neume[\play].value;
                3.0.wait;
                node.free;
                "MEASURE bass=% bell=% air=% level=%"
                .format(gates[\bass] ? 0, gates[\bell] ? 0, gates[\air] ? 0, level).postln;
            }).play(AppClock);
        },
        "reconnect", { ~neume[\reconnect].value },
        "shutdown", { ~neume[\shutdown].value }
    );
}, '/neume/smoke', recvPort: ~neume[\languagePort]);
)
