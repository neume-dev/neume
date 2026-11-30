// Neume to SuperCollider 3.14.1 reference edge.
//
// Start a private scsynth:
//   sclang neume-supercollider.scd start
//
// Attach to an existing scsynth on UDP 57111:
//   sclang neume-supercollider.scd attach
//
// The file is readable support code, not a second Neume session model. Neume
// owns scheduling and canonical controls. This script maps the integration's
// fixed OSC identities to explicit SuperCollider synth and node identities.

(
var requiredVersion = "3.14.1";
var modeArgument = thisProcess.argv.detect({ |argument|
    (argument == "start") or: { argument == "attach" }
});

if(Main.version != requiredVersion, {
    Error(
        "Neume SuperCollider edge requires % but sclang reports %"
        .format(requiredVersion, Main.version)
    ).throw;
});

~neume = IdentityDictionary.new;
~neume[\mode] = if(modeArgument == "attach", { \attach }, { \start });
~neume[\languagePort] = 9012;
~neume[\serverPort] = 57111;
~neume[\neumeAddress] = NetAddr("127.0.0.1", 9000);
~neume[\latencySeconds] = 0.050;
~neume[\groupID] = 2000;
~neume[\ownsServer] = (~neume[\mode] == \start);
~neume[\recovering] = false;
~neume[\shuttingDown] = false;
~neume[\graphReady] = false;

thisProcess.openUDPPort(~neume[\languagePort]);

~neume[\serverOptions] = ServerOptions.new;
~neume[\serverOptions].protocol = \udp;
~neume[\serverOptions].bindAddress = "127.0.0.1";
~neume[\serverOptions].numInputBusChannels = 0;
~neume[\serverOptions].numOutputBusChannels = 2;
~neume[\serverOptions].blockSize = 64;
~neume[\serverOptions].maxLogins = 1;
~neume[\serverOptions].zeroConf = false;
if(~neume[\ownsServer], {
    ~neume[\serverOptions].outDevice = "NEUME_SC_OUTPUT_DEVICE".getenv;
});

~neume[\server] = if(~neume[\mode] == \start, {
    Server(
        \neumeReference,
        NetAddr("127.0.0.1", ~neume[\serverPort]),
        ~neume[\serverOptions],
        0
    )
}, {
    Server.remote(
        \neumeReference,
        NetAddr("127.0.0.1", ~neume[\serverPort]),
        ~neume[\serverOptions],
        0
    )
});
~neume[\server].latency = ~neume[\latencySeconds];

~neume[\voices] = IdentityDictionary[
    \bass -> (
        oscPath: "/neume/sc/bass",
        synthDef: \neumeBass,
        nodeID: 2101,
        frequencyHz: 130.812782650,
        pan: -0.25,
        gain: 0.18
    ),
    \bell -> (
        oscPath: "/neume/sc/bell",
        synthDef: \neumeBell,
        nodeID: 2102,
        frequencyHz: 195.997717991,
        pan: 0.25,
        gain: 0.12
    ),
    \air -> (
        oscPath: "/neume/sc/air",
        synthDef: \neumeAir,
        nodeID: 2103,
        frequencyHz: 329.627556913,
        pan: 0.05,
        gain: 0.08
    )
];

~neume[\synthDefs] = [
    SynthDef(\neumeBass, { |out = 0, gate = 0, amp = 0, freq = 130.812782650, pan = -0.25|
        var envelope = EnvGen.kr(Env.asr(0.008, 1, 0.090), gate, doneAction: 0);
        var tone = Mix([SinOsc.ar(freq), SinOsc.ar(freq * 2, 0, 0.16)]);
        var filtered = LPF.ar(tone, 900);
        Out.ar(out, Pan2.ar(filtered * envelope * amp, pan));
    }),
    SynthDef(\neumeBell, { |out = 0, gate = 0, amp = 0, freq = 195.997717991, pan = 0.25|
        var strike = Decay2.kr(Trig1.kr(gate, 0.001), 0.003, 0.7);
        var partials = Mix.fill(4, { |index|
            SinOsc.ar(freq * [1, 2.01, 3.97, 6.1][index], 0, [1, 0.45, 0.22, 0.1][index])
        });
        Out.ar(out, Pan2.ar(partials * strike * amp, pan));
    }),
    SynthDef(\neumeAir, { |out = 0, gate = 0, amp = 0, freq = 329.627556913, pan = 0.05|
        var envelope = EnvGen.kr(Env.asr(0.18, 1, 0.35), gate, doneAction: 0);
        var breath = BPF.ar(PinkNoise.ar(0.7), freq * 4, 0.3);
        var tone = SinOsc.ar(freq, 0, 0.25) + breath;
        Out.ar(out, Pan2.ar(tone * envelope * amp, pan));
    })
];

~neume[\freeMappedNodes] = {
    var server = ~neume[\server];
    ~neume[\voices].do({ |voice|
        server.sendMsg(\n_free, voice[\nodeID]);
    });
    server.sendMsg(\n_free, ~neume[\groupID]);
};

~neume[\installServerGraph] = {
    var server = ~neume[\server];
    if(server.serverRunning.not, {
        "Neume SuperCollider edge cannot install because scsynth is unavailable".warn;
    }, {
        Routine({
            ~neume[\synthDefs].do({ |definition| definition.send(server) });
            server.sync;
            server.sendMsg(\g_new, ~neume[\groupID], 0, 0);
            ~neume[\voices].do({ |voice|
                server.sendMsg(
                    \s_new,
                    voice[\synthDef],
                    voice[\nodeID],
                    0,
                    ~neume[\groupID],
                    \freq,
                    voice[\frequencyHz],
                    \pan,
                    voice[\pan],
                    \gate,
                    0,
                    \amp,
                    0
                );
            });
            server.sync;
            ~neume[\graphReady] = true;
            ~neume[\recovering] = false;
            "Neume SuperCollider graph installed on UDP % with % second latency"
            .format(~neume[\serverPort], ~neume[\latencySeconds]).postln;
        }).play(AppClock);
    });
};

~neume[\connect] = {
    var server = ~neume[\server];
    if(~neume[\mode] == \start, {
        server.waitForBoot({ ~neume[\installServerGraph].value });
    }, {
        server.startAliveThread(0);
        server.doWhenBooted({ ~neume[\installServerGraph].value });
        "Neume SuperCollider edge is attaching to scsynth UDP 57111".postln;
    });
};

~neume[\reconnect] = {
    if(~neume[\recovering].not and: { ~neume[\graphReady].not }, {
        ~neume[\recovering] = true;
        ~neume[\shuttingDown] = false;
        "Neume SuperCollider edge is reconnecting".warn;
        ~neume[\connect].value;
    });
};

ServerBoot.add({ |server|
    if(server === ~neume[\server], {
        "Neume SuperCollider edge observed scsynth boot".postln;
    });
}, ~neume[\server]);

~neume[\serverLost] = {
    if(~neume[\graphReady] and: { ~neume[\shuttingDown].not }, {
        ~neume[\graphReady] = false;
        "Neume SuperCollider edge lost scsynth UDP 57111".warn;
        if(~neume[\ownsServer], {
            AppClock.sched(1.0, {
                ~neume[\reconnect].value;
                nil
            });
        }, {
            // Loopback servers are local to SuperCollider even in attach mode.
            // Its next status reply must establish a fresh notification registration.
            ~neume[\server].statusWatcher.notified = false;
            "Attach mode does not restart a server it does not own. Run ~neume[\\reconnect].value after scsynth returns.".warn;
        });
    });
};

ServerQuit.add({ |server|
    if(server === ~neume[\server], { ~neume[\serverLost].value });
}, ~neume[\server]);

// A remotely managed server can become unresponsive without firing ServerQuit.
~neume[\serverStatus] = SimpleController(~neume[\server]);
~neume[\serverStatus].put(\serverRunning, { |server|
    if(server.unresponsive, { ~neume[\serverLost].value });
});

~neume[\voices].keysValuesDo({ |name, voice|
    OSCdef(
        ("neume_" ++ name).asSymbol,
        { |message, time, address, receivePort|
            var velocity = message[1].asFloat.clip(0, 1);
            var gate = if(velocity > 0, { 1 }, { 0 });
            var server = ~neume[\server];
            if(~neume[\graphReady] and: { server.serverRunning }, {
                server.sendBundle(
                    ~neume[\latencySeconds],
                    [\n_set, voice[\nodeID], \gate, gate, \amp, velocity * voice[\gain]]
                );
            }, {
                "Dropped Neume event for % because scsynth is unavailable"
                .format(name).warn;
            });
        },
        voice[\oscPath],
        nil,
        ~neume[\languagePort]
    );
});

// These functions send only canonical owner-derived paths. They can be called
// from a controller, another SuperCollider routine, or the interpreter.
~neume[\play] = { ~neume[\neumeAddress].sendMsg("/transport/play") };
~neume[\stop] = { ~neume[\neumeAddress].sendMsg("/transport/stop") };
~neume[\bpm] = { |value = 96| ~neume[\neumeAddress].sendMsg("/transport/bpm", value.asFloat) };
~neume[\cutoff] = { |value = 1800| ~neume[\neumeAddress].sendMsg("/synths/neume_voice/cutoff", value.asFloat) };
~neume[\pan] = { |value = 0| ~neume[\neumeAddress].sendMsg("/tracks/neume_voice/pan", value.asFloat) };
~neume[\status] = {
    "Neume mode %, sclang UDP %, scsynth UDP %, running %, latency % seconds"
    .format(
        ~neume[\mode],
        ~neume[\languagePort],
        ~neume[\serverPort],
        ~neume[\server].serverRunning,
        ~neume[\latencySeconds]
    ).postln;
};
~neume[\shutdown] = {
    ~neume[\shuttingDown] = true;
    ~neume[\serverStatus].remove;
    ~neume[\voices].keysDo({ |name| OSCdef(("neume_" ++ name).asSymbol).free });
    ~neume[\freeMappedNodes].value;
    if(~neume[\ownsServer], { ~neume[\server].quit });
    "Neume SuperCollider edge stopped".postln;
};

~neume[\connect].value;
~neume[\status].value;
)
