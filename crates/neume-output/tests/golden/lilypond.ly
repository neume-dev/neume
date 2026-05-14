\version "2.24.0"

\header {
  title = "Fugue Fixture"
}

\score {
  \new Staff {
    \set Staff.instrumentName = "fugue4"
    \tempo 4 = 120
    \time 4/4
    \fixed c'' {
      c'4 e2 g,2 c,1 d'4
    }
  }
  \layout { }
  \midi { }
}

