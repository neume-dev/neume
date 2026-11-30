TempoClock.default .tempo =120 / 60; // @neume voice lead on synth = ""
Pdef (\lead,Pbind (\dur,Pseq ([1,Rest (1),1,1],1),\midinote,Pseq ([69,60,72,76],1),\amp,Pseq ([0.7874015748031497,0,0.6299212598425197,0.47244094488188976],1),\neumeBus,\synth)).play ;
