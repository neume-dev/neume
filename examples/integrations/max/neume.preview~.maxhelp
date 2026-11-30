{
  "patcher": {
    "fileversion": 1,
    "rect": [
      100,
      100,
      620,
      370
    ],
    "boxes": [
      {
        "box": {
          "id": "title",
          "maxclass": "comment",
          "patching_rect": [
            20,
            18,
            500,
            22
          ],
          "text": "Play a prepared Neume preview at the Max vector rate."
        }
      },
      {
        "box": {
          "id": "explain",
          "maxclass": "comment",
          "patching_rect": [
            20,
            50,
            540,
            22
          ],
          "text": "Replace FIXTURE_DIRECTORY with your shared/fixtures path, then choose a score."
        }
      },
      {
        "box": {
          "id": "cycle",
          "maxclass": "message",
          "patching_rect": [
            20,
            90,
            510,
            22
          ],
          "text": "read \"FIXTURE_DIRECTORY\" cycle-flower 48000"
        }
      },
      {
        "box": {
          "id": "yaman",
          "maxclass": "message",
          "patching_rect": [
            20,
            123,
            510,
            22
          ],
          "text": "read \"FIXTURE_DIRECTORY\" yaman-in-teental 48000"
        }
      },
      {
        "box": {
          "id": "status",
          "maxclass": "message",
          "patching_rect": [
            20,
            156,
            70,
            22
          ],
          "text": "status"
        }
      },
      {
        "box": {
          "id": "source",
          "maxclass": "newobj",
          "patching_rect": [
            20,
            198,
            120,
            22
          ],
          "text": "neume.preview~"
        }
      },
      {
        "box": {
          "id": "dac",
          "maxclass": "newobj",
          "patching_rect": [
            20,
            246,
            140,
            22
          ],
          "text": "ezdac~ @local 1"
        }
      },
      {
        "box": {
          "id": "rate",
          "maxclass": "comment",
          "patching_rect": [
            20,
            304,
            490,
            22
          ],
          "text": "Use 44100 in the read message when the Max audio engine runs at 44.1 kHz."
        }
      }
    ],
    "lines": [
      {
        "patchline": {
          "source": [
            "cycle",
            0
          ],
          "destination": [
            "source",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "yaman",
            0
          ],
          "destination": [
            "source",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "status",
            0
          ],
          "destination": [
            "source",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "source",
            0
          ],
          "destination": [
            "dac",
            0
          ]
        }
      },
      {
        "patchline": {
          "source": [
            "source",
            1
          ],
          "destination": [
            "dac",
            1
          ]
        }
      }
    ]
  }
}
