{
  "patcher": {
    "fileversion": 1,
    "appversion": {
      "major": 8,
      "minor": 6,
      "revision": 5,
      "architecture": "x64",
      "modernui": 1
    },
    "classnamespace": "box",
    "rect": [
      120.0,
      100.0,
      705.0,
      405.0
    ],
    "boxes": [
      {
        "box": {
          "id": "obj-1",
          "maxclass": "comment",
          "patching_rect": [
            20.0,
            18.0,
            380.0,
            22.0
          ],
          "text": "Follow the Live transport in Neume",
          "varname": "title"
        }
      },
      {
        "box": {
          "id": "obj-2",
          "maxclass": "newobj",
          "patching_rect": [
            20.0,
            60.0,
            100.0,
            22.0
          ],
          "text": "live.thisdevice",
          "numinlets": 1,
          "numoutlets": 3,
          "varname": "ready"
        }
      },
      {
        "box": {
          "id": "obj-3",
          "maxclass": "message",
          "patching_rect": [
            20.0,
            95.0,
            100.0,
            22.0
          ],
          "text": "path live_set",
          "varname": "song"
        }
      },
      {
        "box": {
          "id": "obj-4",
          "maxclass": "newobj",
          "patching_rect": [
            20.0,
            130.0,
            65.0,
            22.0
          ],
          "text": "live.path",
          "numinlets": 1,
          "numoutlets": 3,
          "varname": "song-path"
        }
      },
      {
        "box": {
          "id": "obj-5",
          "maxclass": "newobj",
          "patching_rect": [
            155.0,
            130.0,
            145.0,
            22.0
          ],
          "text": "live.observer is_playing",
          "numinlets": 2,
          "numoutlets": 2,
          "varname": "observe"
        }
      },
      {
        "box": {
          "id": "obj-6",
          "maxclass": "toggle",
          "patching_rect": [
            20.0,
            176.0,
            24.0,
            22.0
          ],
          "parameter_enable": 0,
          "varname": "follow"
        }
      },
      {
        "box": {
          "id": "obj-7",
          "maxclass": "comment",
          "patching_rect": [
            57.0,
            176.0,
            300.0,
            22.0
          ],
          "text": "Follow Live (off when the patch opens)",
          "varname": "follow-label"
        }
      },
      {
        "box": {
          "id": "obj-8",
          "maxclass": "newobj",
          "patching_rect": [
            20.0,
            211.0,
            50.0,
            22.0
          ],
          "text": "t b i",
          "numinlets": 1,
          "numoutlets": 2,
          "varname": "arm-then-read"
        }
      },
      {
        "box": {
          "id": "obj-9",
          "maxclass": "newobj",
          "patching_rect": [
            155.0,
            247.0,
            65.0,
            22.0
          ],
          "text": "gate 1 0",
          "numinlets": 2,
          "numoutlets": 1,
          "varname": "gate"
        }
      },
      {
        "box": {
          "id": "obj-10",
          "maxclass": "newobj",
          "patching_rect": [
            155.0,
            282.0,
            65.0,
            22.0
          ],
          "text": "sel 0 1",
          "numinlets": 1,
          "numoutlets": 3,
          "varname": "route"
        }
      },
      {
        "box": {
          "id": "obj-11",
          "maxclass": "message",
          "patching_rect": [
            85.0,
            317.0,
            115.0,
            22.0
          ],
          "text": "/transport/stop",
          "varname": "stop"
        }
      },
      {
        "box": {
          "id": "obj-12",
          "maxclass": "message",
          "patching_rect": [
            218.0,
            317.0,
            115.0,
            22.0
          ],
          "text": "/transport/play",
          "varname": "play"
        }
      },
      {
        "box": {
          "id": "obj-13",
          "maxclass": "newobj",
          "patching_rect": [
            155.0,
            352.0,
            154.0,
            22.0
          ],
          "text": "udpsend 127.0.0.1 9002",
          "numinlets": 1,
          "numoutlets": 0,
          "varname": "udp"
        }
      },
      {
        "box": {
          "id": "obj-14",
          "maxclass": "comment",
          "patching_rect": [
            390.0,
            18.0,
            300.0,
            22.0
          ],
          "text": "List the selected clip’s Live Object Model properties",
          "varname": "inspect-label"
        }
      },
      {
        "box": {
          "id": "obj-15",
          "maxclass": "button",
          "patching_rect": [
            390.0,
            60.0,
            24.0,
            22.0
          ],
          "varname": "inspect"
        }
      },
      {
        "box": {
          "id": "obj-16",
          "maxclass": "newobj",
          "patching_rect": [
            390.0,
            95.0,
            65.0,
            22.0
          ],
          "text": "t b b",
          "numinlets": 1,
          "numoutlets": 2,
          "varname": "select-then-inspect"
        }
      },
      {
        "box": {
          "id": "obj-17",
          "maxclass": "message",
          "patching_rect": [
            486.0,
            130.0,
            182.0,
            22.0
          ],
          "text": "path live_set view detail_clip",
          "varname": "clip"
        }
      },
      {
        "box": {
          "id": "obj-18",
          "maxclass": "newobj",
          "patching_rect": [
            486.0,
            165.0,
            65.0,
            22.0
          ],
          "text": "live.path",
          "numinlets": 1,
          "numoutlets": 3,
          "varname": "clip-path"
        }
      },
      {
        "box": {
          "id": "obj-19",
          "maxclass": "message",
          "patching_rect": [
            390.0,
            165.0,
            65.0,
            22.0
          ],
          "text": "getinfo",
          "varname": "info"
        }
      },
      {
        "box": {
          "id": "obj-20",
          "maxclass": "newobj",
          "patching_rect": [
            390.0,
            200.0,
            75.0,
            22.0
          ],
          "text": "live.object",
          "numinlets": 2,
          "numoutlets": 1,
          "varname": "clip-object"
        }
      },
      {
        "box": {
          "id": "obj-21",
          "maxclass": "newobj",
          "patching_rect": [
            390.0,
            235.0,
            135.0,
            22.0
          ],
          "text": "print neume-live-clip",
          "numinlets": 1,
          "numoutlets": 0,
          "varname": "clip-console"
        }
      }
    ],
    "lines": [
      {
        "patchline": {
          "source": [
            "obj-2",
            0
          ],
          "destination": [
            "obj-3",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-3",
            0
          ],
          "destination": [
            "obj-4",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-4",
            0
          ],
          "destination": [
            "obj-5",
            1
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-5",
            0
          ],
          "destination": [
            "obj-9",
            1
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-6",
            0
          ],
          "destination": [
            "obj-8",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-8",
            1
          ],
          "destination": [
            "obj-9",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-8",
            0
          ],
          "destination": [
            "obj-5",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-9",
            0
          ],
          "destination": [
            "obj-10",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-10",
            0
          ],
          "destination": [
            "obj-11",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-10",
            1
          ],
          "destination": [
            "obj-12",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-11",
            0
          ],
          "destination": [
            "obj-13",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-12",
            0
          ],
          "destination": [
            "obj-13",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-15",
            0
          ],
          "destination": [
            "obj-16",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-16",
            1
          ],
          "destination": [
            "obj-17",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-17",
            0
          ],
          "destination": [
            "obj-18",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-18",
            0
          ],
          "destination": [
            "obj-20",
            1
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-16",
            0
          ],
          "destination": [
            "obj-19",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-19",
            0
          ],
          "destination": [
            "obj-20",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "obj-20",
            0
          ],
          "destination": [
            "obj-21",
            0
          ]
        }
      }
    ]
  }
}
