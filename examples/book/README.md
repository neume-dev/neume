# Executable book examples

Each subdirectory is one staged tutorial. Markdown chapters include these
files directly, and `cargo test -p neume-dsl --test book_examples` enforces
that every `.neu` file is included, parses, schedules, and round-trips.

The directories are organized by the musical problem taught:

- `fugue/`: imitation, exposition, and MIDI-event effects;
- `hindustani/`: Yaman and teental studies;
- `javanese/`: colotomic cycles and bounded density;
- `balinese/`: complementary interlocking;
- `son-clave/`: orientation and ensemble roles;
- `ottoman-aksak/`: asymmetric usul grouping;
- `maqam-rast/`: intonation, phrase poles, and sayr.

Put progressive teaching programs here. Put finished standalone works in
`../compositions/`, and examples that depend on locally installed plug-ins or
devices in `../integrations/`.
