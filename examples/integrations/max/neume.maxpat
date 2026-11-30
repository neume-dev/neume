{
  "patcher": {
    "fileversion": 1,
    "appversion": {
      "major": 9,
      "minor": 0,
      "revision": 5,
      "architecture": "arm64",
      "modernui": 1
    },
    "rect": [
      96,
      84,
      700,
      565
    ],
    "boxes": [
      {
        "box": {
          "id": "header",
          "maxclass": "comment",
          "patching_rect": [
            24,
            16,
            570,
            22
          ],
          "fontsize": 17.0,
          "text": "Neume and standalone Max"
        }
      },
      {
        "box": {
          "id": "setup",
          "maxclass": "comment",
          "patching_rect": [
            24,
            52,
            640,
            22
          ],
          "text": "Choose the companion and audio profile, then connect. Replies appear in the Max Console."
        }
      },
      {
        "box": {
          "id": "binary",
          "maxclass": "message",
          "patching_rect": [
            24,
            84,
            145,
            22
          ],
          "text": "Choose companion"
        }
      },
      {
        "box": {
          "id": "binary-file",
          "maxclass": "newobj",
          "patching_rect": [
            24,
            116,
            145,
            22
          ],
          "text": "opendialog"
        }
      },
      {
        "box": {
          "id": "binary-send",
          "maxclass": "newobj",
          "patching_rect": [
            24,
            148,
            145,
            22
          ],
          "text": "prepend binary"
        }
      },
      {
        "box": {
          "id": "profile",
          "maxclass": "message",
          "patching_rect": [
            249,
            84,
            145,
            22
          ],
          "text": "Choose audio profile"
        }
      },
      {
        "box": {
          "id": "profile-file",
          "maxclass": "newobj",
          "patching_rect": [
            249,
            116,
            145,
            22
          ],
          "text": "opendialog"
        }
      },
      {
        "box": {
          "id": "profile-send",
          "maxclass": "newobj",
          "patching_rect": [
            249,
            148,
            145,
            22
          ],
          "text": "prepend profile"
        }
      },
      {
        "box": {
          "id": "connect",
          "maxclass": "message",
          "patching_rect": [
            464,
            84,
            68,
            22
          ],
          "text": "connect"
        }
      },
      {
        "box": {
          "id": "disconnect",
          "maxclass": "message",
          "patching_rect": [
            541,
            84,
            79,
            22
          ],
          "text": "disconnect"
        }
      },
      {
        "box": {
          "id": "fixture-label",
          "maxclass": "comment",
          "patching_rect": [
            24,
            190,
            570,
            22
          ],
          "text": "Open a score, then inspect its realization or try a revision-checked edit."
        }
      },
      {
        "box": {
          "id": "action-0",
          "maxclass": "message",
          "patching_rect": [
            24,
            218,
            78,
            22
          ],
          "text": "open cycle"
        }
      },
      {
        "box": {
          "id": "action-1",
          "maxclass": "message",
          "patching_rect": [
            122,
            218,
            85,
            22
          ],
          "text": "open yaman"
        }
      },
      {
        "box": {
          "id": "action-2",
          "maxclass": "message",
          "patching_rect": [
            220,
            218,
            70,
            22
          ],
          "text": "inspect"
        }
      },
      {
        "box": {
          "id": "action-3",
          "maxclass": "message",
          "patching_rect": [
            318,
            218,
            64,
            22
          ],
          "text": "edit"
        }
      },
      {
        "box": {
          "id": "action-4",
          "maxclass": "message",
          "patching_rect": [
            416,
            218,
            73,
            22
          ],
          "text": "discover"
        }
      },
      {
        "box": {
          "id": "action-5",
          "maxclass": "message",
          "patching_rect": [
            514,
            218,
            65,
            22
          ],
          "text": "status"
        }
      },
      {
        "box": {
          "id": "app",
          "maxclass": "newobj",
          "patching_rect": [
            24,
            268,
            290,
            22
          ],
          "text": "node.script neume-max.js @autostart 1"
        }
      },
      {
        "box": {
          "id": "recv",
          "maxclass": "newobj",
          "patching_rect": [
            24,
            303,
            173,
            22
          ],
          "text": "print neume-application"
        }
      },
      {
        "box": {
          "id": "control-label",
          "maxclass": "comment",
          "patching_rect": [
            24,
            359,
            580,
            22
          ],
          "text": "OSC transport and tempo. Use status to check what the Neume callback adopted."
        }
      },
      {
        "box": {
          "id": "play",
          "maxclass": "message",
          "patching_rect": [
            24,
            389,
            110,
            22
          ],
          "text": "/transport/play"
        }
      },
      {
        "box": {
          "id": "stop",
          "maxclass": "message",
          "patching_rect": [
            148,
            389,
            110,
            22
          ],
          "text": "/transport/stop"
        }
      },
      {
        "box": {
          "id": "bpm",
          "maxclass": "flonum",
          "patching_rect": [
            275,
            389,
            68,
            22
          ],
          "minimum": 30.0,
          "maximum": 300.0
        }
      },
      {
        "box": {
          "id": "bpm-path",
          "maxclass": "newobj",
          "patching_rect": [
            275,
            425,
            185,
            22
          ],
          "text": "prepend /transport/bpm"
        }
      },
      {
        "box": {
          "id": "udp",
          "maxclass": "newobj",
          "patching_rect": [
            24,
            465,
            186,
            22
          ],
          "text": "udpsend 127.0.0.1 9012"
        }
      },
      {
        "box": {
          "id": "footer",
          "maxclass": "comment",
          "patching_rect": [
            24,
            509,
            605,
            22
          ],
          "text": "Discovery uses port 5680. Application commands use the companion's private pipe."
        }
      }
    ],
    "lines": [
      {
        "patchline": {
          "source": [
            "binary",
            0
          ],
          "destination": [
            "binary-file",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "binary-file",
            0
          ],
          "destination": [
            "binary-send",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "binary-send",
            0
          ],
          "destination": [
            "app",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "profile",
            0
          ],
          "destination": [
            "profile-file",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "profile-file",
            0
          ],
          "destination": [
            "profile-send",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "profile-send",
            0
          ],
          "destination": [
            "app",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "connect",
            0
          ],
          "destination": [
            "app",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "disconnect",
            0
          ],
          "destination": [
            "app",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "action-0",
            0
          ],
          "destination": [
            "app",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "action-1",
            0
          ],
          "destination": [
            "app",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "action-2",
            0
          ],
          "destination": [
            "app",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "action-3",
            0
          ],
          "destination": [
            "app",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "action-4",
            0
          ],
          "destination": [
            "app",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "action-5",
            0
          ],
          "destination": [
            "app",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "app",
            0
          ],
          "destination": [
            "recv",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "bpm",
            0
          ],
          "destination": [
            "bpm-path",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "play",
            0
          ],
          "destination": [
            "udp",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "stop",
            0
          ],
          "destination": [
            "udp",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "bpm-path",
            0
          ],
          "destination": [
            "udp",
            0
          ]
        }
      }
    ]
  }
}
