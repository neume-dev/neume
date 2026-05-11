//! [`Genre`] data type and the named-genre registry.
//!
//! A `Genre` is a *point in joint axis-feature-space*: it picks (or
//! leaves unconstrained) a feature bundle for each of the nine
//! orthogonal axes plus optional parameter bindings, idiom
//! preferences, and a list of parent genres it refines.
//!
//! This crate ships only the data carrier and the registry of named
//! genre inhabitations. The colimit-based `compose_genres` operator
//! (panproto pushout over a shared sub-genre) lives on top of the
//! panproto Theory layer and is a separate piece of work.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_features::{
    ControlFeatures, FormFeatures, GrooveFeatures, InteractionFeatures, MotifFeatures, Parameters,
    PitchFeatures, RhythmFeatures, SpaceFeatures, TimbreFeatures,
};
use serde::{Deserialize, Serialize};

use crate::control_recipes::control_recipe;
use crate::form_recipes::form_recipe;
use crate::groove_recipes::groove_recipe;
use crate::interaction_recipes::interaction_recipe;
use crate::motif_recipes::motif_recipe;
use crate::pitch_recipes::pitch_recipe;
use crate::rhythm_recipes::rhythm_recipe;
use crate::space_recipes::space_recipe;
use crate::timbre_recipes::timbre_recipe;

/// A point in joint axis-feature-space.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Genre {
    /// Unique genre identifier.
    pub name: String,
    /// Free-form scholarly notes.
    pub description: String,

    /// Pitch-axis feature bundle (`None` leaves the axis unconstrained).
    pub pitch: Option<PitchFeatures>,
    /// Rhythm-axis feature bundle.
    pub rhythm: Option<RhythmFeatures>,
    /// Form-axis feature bundle.
    pub form: Option<FormFeatures>,
    /// Motif-axis feature bundle.
    pub motif: Option<MotifFeatures>,
    /// Interaction-axis feature bundle.
    pub interaction: Option<InteractionFeatures>,
    /// Timbre-axis feature bundle.
    pub timbre: Option<TimbreFeatures>,
    /// Space-axis feature bundle.
    pub space: Option<SpaceFeatures>,
    /// Control-axis feature bundle.
    pub control: Option<ControlFeatures>,
    /// Groove-axis feature bundle.
    pub groove: Option<GrooveFeatures>,

    /// Concrete values at sites the features leave free; keyed by
    /// `"<axis>.<param>"` (e.g. `"rhythm.sam"`,
    /// `"pitch.fundamental_hz"`).
    pub parameter_bindings: Parameters,

    /// Names of idiom patterns the genre reaches for (advisory).
    pub pattern_preferences: Vec<String>,
    /// Names of interaction recipes (kotekan, dub-skank, ...) the
    /// genre invokes (advisory).
    pub interaction_recipes: Vec<String>,
    /// `role -> (generator_name, ...)`: preferred voice-shape
    /// generators per role.
    pub generator_preferences: HashMap<String, Vec<String>>,

    /// Names of genres this one refines; the colimit operator walks
    /// the transitive closure.
    pub refines: Vec<String>,
    /// Bibliographic / scholarly references.
    pub references: Vec<String>,
}

impl Genre {
    /// Construct a minimally-populated genre with just a name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// True iff every axis is unconstrained.
    pub fn is_pure_meta(&self) -> bool {
        self.pitch.is_none()
            && self.rhythm.is_none()
            && self.form.is_none()
            && self.motif.is_none()
            && self.interaction.is_none()
            && self.timbre.is_none()
            && self.space.is_none()
            && self.control.is_none()
            && self.groove.is_none()
    }
}

/// Default starting genre identifier for new projects.
pub const DEFAULT_GENRE: &str = "western_12tet";

fn axis<F, T>(name: &str, lookup: F) -> Option<T>
where
    F: Fn(&str) -> Option<&'static T>,
    T: Clone + 'static,
{
    lookup(name).cloned()
}

fn build_named_genres() -> HashMap<&'static str, Genre> {
    let mut m: HashMap<&'static str, Genre> = HashMap::new();

    m.insert(
        "western_12tet",
        Genre {
            name: "western_12tet".into(),
            description: "Standard Western 12-TET, sectional pop form, \
                          western pitched motif, 4/4 metric rhythm."
                .into(),
            pitch: axis("12tet", pitch_recipe),
            rhythm: axis("western_44", rhythm_recipe),
            form: axis("sectional_pop", form_recipe),
            motif: axis("western_pitched", motif_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "western_24edo",
        Genre {
            name: "western_24edo".into(),
            description: "Quarter-tone microtonal Western (Maqam-friendly).".into(),
            pitch: axis("24edo", pitch_recipe),
            rhythm: axis("western_44", rhythm_recipe),
            form: axis("sectional_pop", form_recipe),
            motif: axis("western_pitched", motif_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "western_just",
        Genre {
            name: "western_just".into(),
            description: "Just intonation Western (Partch / Tenney lineage).".into(),
            pitch: axis("just", pitch_recipe),
            rhythm: axis("western_44", rhythm_recipe),
            form: axis("sectional_pop", form_recipe),
            motif: axis("western_pitched", motif_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "carnatic",
        Genre {
            name: "carnatic".into(),
            description: "Carnatic: 22-śruti pitch, adi tāla rhythm, \
                          Carnatic raga form, sangati motif."
                .into(),
            pitch: axis("sruti_22", pitch_recipe),
            rhythm: axis("carnatic_adi", rhythm_recipe),
            form: axis("raga_carnatic", form_recipe),
            motif: axis("carnatic_sangati", motif_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "hindustani",
        Genre {
            name: "hindustani".into(),
            description: "Hindustani: 22-śruti pitch, teental rhythm, \
                          Hindustani raga form, tan motif."
                .into(),
            pitch: axis("sruti_22", pitch_recipe),
            rhythm: axis("hindustani_teental", rhythm_recipe),
            form: axis("raga_hindustani", form_recipe),
            motif: axis("hindustani_tan", motif_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "balinese_kebyar",
        Genre {
            name: "balinese_kebyar".into(),
            description: "Balinese kebyar: pelog pitch, kotekan rhythm, \
                          kebyar form, rhythm-template motif."
                .into(),
            pitch: axis("pelog", pitch_recipe),
            rhythm: axis("kotekan_polos_sangsih", rhythm_recipe),
            form: axis("balinese_kebyar", form_recipe),
            motif: axis("rhythm_template", motif_recipe),
            interaction: axis("kotekan_polos_sangsih", interaction_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "javanese_gendhing",
        Genre {
            name: "javanese_gendhing".into(),
            description: "Javanese gendhing: slendro pitch, kotekan rhythm, \
                          gendhing form, rhythm-template motif."
                .into(),
            pitch: axis("slendro", pitch_recipe),
            rhythm: axis("kotekan_polos_sangsih", rhythm_recipe),
            form: axis("gendhing", form_recipe),
            motif: axis("rhythm_template", motif_recipe),
            interaction: axis("kotekan_polos_sangsih", interaction_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "spectral",
        Genre {
            name: "spectral".into(),
            description: "Spectral: harmonic-series pitch, free rhythm, \
                          spectral-arc form, spectral-figure motif."
                .into(),
            pitch: axis("spectral", pitch_recipe),
            rhythm: axis("free", rhythm_recipe),
            form: axis("spectral_arc", form_recipe),
            motif: axis("spectral_figure", motif_recipe),
            timbre: axis("spectral_template", timbre_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "stochastic_xenakis",
        Genre {
            name: "stochastic_xenakis".into(),
            description: "Xenakis: stochastic pitch, polymetric rhythm, \
                          process-grammar form, grammar-nonterminal motif."
                .into(),
            pitch: axis("stochastic", pitch_recipe),
            rhythm: axis("polymetric_4v3", rhythm_recipe),
            form: axis("process_grammar", form_recipe),
            motif: axis("grammar_nonterminal", motif_recipe),
            control: axis("brownian", control_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "concrete_schaeffer",
        Genre {
            name: "concrete_schaeffer".into(),
            description: "Musique concrète: found-object pitch, free rhythm, \
                          indeterminate form, sound-object motif."
                .into(),
            pitch: axis("found_object", pitch_recipe),
            rhythm: axis("free", rhythm_recipe),
            form: axis("indeterminate_mobile", form_recipe),
            motif: axis("sound_object", motif_recipe),
            timbre: axis("granular_cloud", timbre_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "graphic_indeterminate",
        Genre {
            name: "graphic_indeterminate".into(),
            description: "Graphic notation indeterminate (Cardew, Brown, Wolff): \
                          graphic pitch, free rhythm, indeterminate form, \
                          graphic-gesture motif."
                .into(),
            pitch: axis("graphic", pitch_recipe),
            rhythm: axis("free", rhythm_recipe),
            form: axis("indeterminate_mobile", form_recipe),
            motif: axis("graphic_gesture", motif_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "free_atonal",
        Genre {
            name: "free_atonal".into(),
            description: "Free atonal pc-set work (Forte / Lewin): free pitch, \
                          polymetric rhythm, through-composed form, atonal \
                          set-class motif."
                .into(),
            pitch: axis("free", pitch_recipe),
            rhythm: axis("polymetric_3v2", rhythm_recipe),
            form: axis("through_composed", form_recipe),
            motif: axis("atonal_set_class", motif_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "ambient",
        Genre {
            name: "ambient".into(),
            description: "Ambient: drone-supported sustained textures with \
                          gradual sectional development. Tradition-agnostic."
                .into(),
            form: axis("sectional_ambient", form_recipe),
            interaction: axis("sustained_under_pulse", interaction_recipe),
            groove: axis("free_rubato", groove_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "drone",
        Genre {
            name: "drone".into(),
            description: "Drone: extended sustained pitches as structural ground \
                          (Young, Radigue, Palestine)."
                .into(),
            interaction: axis("sustained_under_pulse", interaction_recipe),
            timbre: axis("granular_cloud", timbre_recipe),
            control: axis("lfo_sine", control_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "techno",
        Genre {
            name: "techno".into(),
            description: "Techno: 4-on-the-floor metric privilege, kick-bass \
                          interlock, rhythmic minimalism."
                .into(),
            rhythm: axis("western_44", rhythm_recipe),
            interaction: axis("pocket_layer", interaction_recipe),
            groove: axis("strict_grid", groove_recipe),
            interaction_recipes: vec!["kick_bass_pocket".into()],
            ..Genre::default()
        },
    );

    m.insert(
        "ambient_techno",
        Genre {
            name: "ambient_techno".into(),
            description: "Ambient + techno: sustained textures over a pulse with \
                          kick-bass interlock."
                .into(),
            refines: vec!["ambient".into(), "techno".into()],
            ..Genre::default()
        },
    );

    m.insert(
        "minimalism_processual",
        Genre {
            name: "minimalism_processual".into(),
            description: "Process-music minimalism (Reich, Glass): audible \
                          gradual processes drive form."
                .into(),
            interaction: axis("hocket", interaction_recipe),
            control: axis("brownian", control_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "generative",
        Genre {
            name: "generative".into(),
            description: "Generative composition: rules / chance / modular \
                          processes drive content."
                .into(),
            control: axis("brownian", control_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "voice_leading_focus",
        Genre {
            name: "voice_leading_focus".into(),
            description: "Tymoczko-style voice-leading: minimal-distance \
                          chord-to-chord motion in the orbifold S^n/S_n."
                .into(),
            interaction: axis("voice_leading", interaction_recipe),
            ..Genre::default()
        },
    );

    let mut coleman_axis_bindings = Parameters::new();
    coleman_axis_bindings.insert(
        "project.coleman_axis_enabled".into(),
        serde_json::Value::Bool(true),
    );
    m.insert(
        "coleman_axis",
        Genre {
            name: "coleman_axis".into(),
            description: "Coleman tonal-axis traversal across tracks: spiral of \
                          tonal centers as a project-wide arc."
                .into(),
            parameter_bindings: coleman_axis_bindings,
            ..Genre::default()
        },
    );

    register_world_traditions(&mut m);
    register_mid_tree_genres(&mut m);
    register_microgenres(&mut m);

    m
}

// ---------------------------------------------------------------------------
// helpers for the world / mid-tree / microgenre tables
// ---------------------------------------------------------------------------

/// Build a Parameters map from `(key, value)` pairs.
fn params(pairs: &[(&str, serde_json::Value)]) -> Parameters {
    let mut p = Parameters::new();
    for (k, v) in pairs {
        p.insert((*k).to_owned(), v.clone());
    }
    p
}

/// Convenience: produce a `Vec<String>` from `&[&str]`.
fn names(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// Bind a tempo center (BPM) and beats-per-bar in the parameter map.
fn tempo_binding(bpm: f64, beats_per_bar: i64) -> Parameters {
    params(&[
        ("transport.bpm", serde_json::json!(bpm)),
        ("transport.beats_per_bar", serde_json::json!(beats_per_bar)),
    ])
}

// ---------------------------------------------------------------------------
// Phase 3: world traditions (12+ macro-tradition roots)
// ---------------------------------------------------------------------------

fn register_world_traditions(m: &mut HashMap<&'static str, Genre>) {
    m.insert(
        "western_common_practice",
        Genre {
            name: "western_common_practice".into(),
            description: "Western common-practice tonality (Bach through \
                          Brahms): functional harmony, sonata / strophic / \
                          fugue forms, voice-leading discipline."
                .into(),
            pitch: axis("diatonic_major", pitch_recipe),
            rhythm: axis("western_44", rhythm_recipe),
            form: axis("sonata", form_recipe),
            motif: axis("western_pitched", motif_recipe),
            interaction: axis("voice_leading", interaction_recipe),
            refines: names(&["western_12tet"]),
            references: names(&[
                "Hepokoski & Darcy 2006, Elements of Sonata Theory",
                "Schenker 1935, Der freie Satz",
            ]),
            ..Genre::default()
        },
    );

    m.insert(
        "western_modern",
        Genre {
            name: "western_modern".into(),
            description: "Western modernism (Debussy through Webern): extended \
                          tonality, dodecaphony, free atonal pc-set work."
                .into(),
            pitch: axis("twelve_tone_row", pitch_recipe),
            motif: axis("atonal_set_class", motif_recipe),
            form: axis("through_composed", form_recipe),
            refines: names(&["western_12tet"]),
            references: names(&[
                "Schoenberg 1923, Twelve-Tone Composition",
                "Forte 1973, The Structure of Atonal Music",
            ]),
            ..Genre::default()
        },
    );

    m.insert(
        "western_contemporary",
        Genre {
            name: "western_contemporary".into(),
            description: "Post-1945 contemporary classical: spectralism, new \
                          complexity, post-minimalism. Sits above multiple \
                          sub-traditions; refines into spectral, free_atonal, \
                          and minimalism_processual."
                .into(),
            refines: names(&["spectral", "free_atonal", "minimalism_processual"]),
            ..Genre::default()
        },
    );

    m.insert(
        "balinese_semar_pegulingan",
        Genre {
            name: "balinese_semar_pegulingan".into(),
            description: "Balinese semar pegulingan: court chamber gamelan \
                          tuned in 7-tone pelog saih pitu; refined lyrical \
                          repertoire predating gong kebyar."
                .into(),
            pitch: axis("pelog", pitch_recipe),
            rhythm: axis("kotekan_polos_sangsih", rhythm_recipe),
            form: axis("gendhing", form_recipe),
            motif: axis("rhythm_template", motif_recipe),
            interaction: axis("kotekan_polos_sangsih", interaction_recipe),
            refines: names(&["balinese_kebyar"]),
            references: names(&["Tenzer 2000, Gamelan Gong Kebyar"]),
            ..Genre::default()
        },
    );

    m.insert(
        "balinese_gender_wayang",
        Genre {
            name: "balinese_gender_wayang".into(),
            description: "Balinese gender wayang: four-gender ensemble \
                          accompanying shadow-puppet wayang kulit; slendro-tuned \
                          interlocking duo."
                .into(),
            pitch: axis("slendro", pitch_recipe),
            rhythm: axis("kotekan_polos_sangsih", rhythm_recipe),
            form: axis("gendhing", form_recipe),
            interaction: axis("kotekan_empat", interaction_recipe),
            refines: names(&["javanese_gendhing"]),
            ..Genre::default()
        },
    );

    m.insert(
        "javanese_slendro_court",
        Genre {
            name: "javanese_slendro_court".into(),
            description: "Central Javanese court gamelan (Surakarta / \
                          Yogyakarta) in slendro: gendhing with deep colotomic \
                          structure."
                .into(),
            pitch: axis("slendro", pitch_recipe),
            rhythm: axis("kotekan_polos_sangsih", rhythm_recipe),
            form: axis("gendhing", form_recipe),
            motif: axis("rhythm_template", motif_recipe),
            refines: names(&["javanese_gendhing"]),
            references: names(&["Sumarsam 1995, Gamelan: Cultural Interaction"]),
            ..Genre::default()
        },
    );

    m.insert(
        "west_african_jeli",
        Genre {
            name: "west_african_jeli".into(),
            description: "Mande jeli (griot) tradition: kora / balafon / ngoni \
                          accompanying epic-historical song; pentatonic with \
                          ostinato kumbengo cells and improvised birimintingo."
                .into(),
            pitch: axis("pentatonic_minor", pitch_recipe),
            rhythm: axis("bell_122122", rhythm_recipe),
            form: axis("strophic", form_recipe),
            motif: axis("formula", motif_recipe),
            interaction: axis("call_response", interaction_recipe),
            refines: names(&["western_12tet"]),
            references: names(&[
                "Charry 2000, Mande Music",
                "Knight 1973, Mandinka Jaliya",
            ]),
            ..Genre::default()
        },
    );

    m.insert(
        "west_african_sabar",
        Genre {
            name: "west_african_sabar".into(),
            description: "Wolof sabar drumming (Senegal / Gambia): hand-and-stick \
                          ensemble led by the nder; foundation of mbalax."
                .into(),
            rhythm: axis("sabar", rhythm_recipe),
            motif: axis("bell_timeline", motif_recipe),
            interaction: axis("call_response", interaction_recipe),
            groove: axis("mbalax_pocket", groove_recipe),
            references: names(&["Tang 2007, Masters of the Sabar"]),
            ..Genre::default()
        },
    );

    m.insert(
        "central_african_pygmy",
        Genre {
            name: "central_african_pygmy".into(),
            description: "BaAka / Mbenzele / Aka pygmy polyphony (Congo Basin): \
                          interlocking hocketed vocal yodels; hindewhu pipe; \
                          dense additive structure."
                .into(),
            pitch: axis("pentatonic_minor", pitch_recipe),
            rhythm: axis("bell_122122", rhythm_recipe),
            motif: axis("formula", motif_recipe),
            interaction: axis("hocket", interaction_recipe),
            references: names(&[
                "Arom 1991, African Polyphony and Polyrhythm",
                "Sarno 1995, Bayaka recordings",
            ]),
            ..Genre::default()
        },
    );

    m.insert(
        "persian_dastgah",
        Genre {
            name: "persian_dastgah".into(),
            description: "Persian classical dastgah system: seven dastgāh-hā plus \
                          five āvāz, organized around the radif sequence of \
                          gushehs. Koron / sori quartertones."
                .into(),
            pitch: axis("dastgah_microtonal", pitch_recipe),
            form: axis("dastgah_form", form_recipe),
            motif: axis("maqam_seyir", motif_recipe),
            interaction: axis("drone_figure", interaction_recipe),
            references: names(&[
                "During 1991, The Spirit of Sounds",
                "Farhat 1990, The Dastgah Concept in Persian Music",
            ]),
            ..Genre::default()
        },
    );

    m.insert(
        "arabic_maqam",
        Genre {
            name: "arabic_maqam".into(),
            description: "Arabic maqam: melodic-mode system built from ajnās \
                          (3-, 4-, 5-tone units). Foundational across the SWANA \
                          region; taqsim improvisation."
                .into(),
            pitch: axis("maqam_24edo", pitch_recipe),
            form: axis("maqam_form", form_recipe),
            motif: axis("maqam_seyir", motif_recipe),
            interaction: axis("drone_figure", interaction_recipe),
            references: names(&[
                "Marcus 1989, Arab Music Theory in the Modern Period",
                "Touma 1996, The Music of the Arabs",
            ]),
            ..Genre::default()
        },
    );

    m.insert(
        "turkish_makam",
        Genre {
            name: "turkish_makam".into(),
            description: "Turkish makam: 53-EDO Holdrian-comma grid (AEU theory) \
                          with melodic seyir contour; usul cyclic rhythms."
                .into(),
            pitch: axis("makam_53edo", pitch_recipe),
            rhythm: axis("aksak_9_8", rhythm_recipe),
            motif: axis("maqam_seyir", motif_recipe),
            references: names(&["Signell 1977, Makam: Modal Practice in Turkish Art Music"]),
            ..Genre::default()
        },
    );

    m.insert(
        "japanese_gagaku",
        Genre {
            name: "japanese_gagaku".into(),
            description: "Japanese gagaku: imperial court music tradition with \
                          shō / hichiriki / ryūteki; jo-ha-kyū form."
                .into(),
            pitch: axis("gagaku_modes", pitch_recipe),
            form: axis("gagaku_jo_ha_kyu", form_recipe),
            timbre: axis("vocal_formants", timbre_recipe),
            references: names(&["Garfias 1975, Music of a Thousand Autumns"]),
            ..Genre::default()
        },
    );

    m.insert(
        "korean_gugak",
        Genre {
            name: "korean_gugak".into(),
            description: "Korean traditional music (gugak): jeongak court \
                          repertoire and minsogak folk repertoire; nonghyeon \
                          (vibrato) and sigimsae (ornament) as primary expressive \
                          devices."
                .into(),
            pitch: axis("korean_jeongak", pitch_recipe),
            motif: axis("hindustani_tan", motif_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "chinese_opera",
        Genre {
            name: "chinese_opera".into(),
            description: "Chinese xiqu / opera lineages (Peking, Kun, Yue): \
                          stylized melodic banshi systems with formulaic phrase \
                          types and conventional percussion cues."
                .into(),
            pitch: axis("chinese_gongdiao", pitch_recipe),
            motif: axis("formula", motif_recipe),
            interaction: axis("call_response", interaction_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "mongolian_khoomei",
        Genre {
            name: "mongolian_khoomei".into(),
            description: "Mongolian / Tuvan khoomei: throat-singing techniques \
                          (sygyt, kargyraa, borbangnadyr) emphasising specific \
                          harmonic partials over a sustained fundamental."
                .into(),
            pitch: axis("khoomei_overtone", pitch_recipe),
            timbre: axis("spectromorphological", timbre_recipe),
            interaction: axis("drone_figure", interaction_recipe),
            references: names(&["Levin & Süzükei 2006, Where Rivers and Mountains Sing"]),
            ..Genre::default()
        },
    );

    m.insert(
        "samba",
        Genre {
            name: "samba".into(),
            description: "Brazilian samba: Rio-rooted bateria ensemble, syncopated \
                          tamborim / surdo / cuica interlock; carnival roda."
                .into(),
            rhythm: axis("samba_partido_alto", rhythm_recipe),
            form: axis("strophic", form_recipe),
            motif: axis("rhythm_template", motif_recipe),
            interaction: axis("call_response", interaction_recipe),
            groove: axis("samba_swing", groove_recipe),
            parameter_bindings: tempo_binding(98.0, 2),
            references: names(&["McGowan & Pessanha 1991, The Brazilian Sound"]),
            ..Genre::default()
        },
    );

    m.insert(
        "choro",
        Genre {
            name: "choro".into(),
            description: "Brazilian choro: pre-samba urban instrumental style \
                          (Pixinguinha, Jacó do Bandolim); rondo-like form, \
                          virtuosic counterpoint over baião / maxixe cells."
                .into(),
            rhythm: axis("baiao", rhythm_recipe),
            form: axis("aaba_song", form_recipe),
            pitch: axis("diatonic_major", pitch_recipe),
            refines: names(&["western_12tet"]),
            ..Genre::default()
        },
    );

    m.insert(
        "andean_huayno",
        Genre {
            name: "andean_huayno".into(),
            description: "Andean huayno (Peru / Bolivia): pentatonic vocal song \
                          in 2/4 with charango / kena / sikuri accompaniment."
                .into(),
            pitch: axis("pentatonic_minor", pitch_recipe),
            rhythm: axis("western_44", rhythm_recipe),
            form: axis("strophic", form_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "tango",
        Genre {
            name: "tango".into(),
            description: "Argentine tango: Buenos Aires lineage from orquesta \
                          típica (D'Arienzo, Pugliese) to Piazzolla's nuevo tango. \
                          Marcato kick on 1 and 3; bandoneon-led."
                .into(),
            rhythm: axis("western_44", rhythm_recipe),
            pitch: axis("harmonic_minor", pitch_recipe),
            form: axis("aaba_song", form_recipe),
            groove: axis("laid_back", groove_recipe),
            parameter_bindings: tempo_binding(108.0, 4),
            ..Genre::default()
        },
    );

    m.insert(
        "son_cubano",
        Genre {
            name: "son_cubano".into(),
            description: "Son cubano: Oriente-born Afro-Cuban form (Sexteto \
                          Habanero, Trío Matamoros); tres + bongó + clave 2-3 \
                          montuno; ancestor of salsa."
                .into(),
            rhythm: axis("son_clave_2_3", rhythm_recipe),
            form: axis("aaba_song", form_recipe),
            motif: axis("riff_phrase", motif_recipe),
            interaction: axis("call_response", interaction_recipe),
            parameter_bindings: tempo_binding(96.0, 4),
            ..Genre::default()
        },
    );

    m.insert(
        "calypso",
        Genre {
            name: "calypso".into(),
            description: "Trinidadian calypso: kaiso vocal tradition with \
                          extempo wit and tassa / steel-pan accompaniment; 2/2 \
                          backbeat."
                .into(),
            rhythm: axis("western_44", rhythm_recipe),
            form: axis("strophic", form_recipe),
            interaction: axis("call_response", interaction_recipe),
            parameter_bindings: tempo_binding(116.0, 4),
            ..Genre::default()
        },
    );

    m.insert(
        "klezmer",
        Genre {
            name: "klezmer".into(),
            description: "Klezmer: Ashkenazi Jewish dance music; doina laments and \
                          freylekh / bulgar dance forms over Phrygian-dominant \
                          (Ahava Rabbah) modes."
                .into(),
            pitch: axis("phrygian_dominant", pitch_recipe),
            rhythm: axis("aksak_7_8", rhythm_recipe),
            form: axis("aaba_song", form_recipe),
            references: names(&["Sapoznik 1999, Klezmer!"]),
            ..Genre::default()
        },
    );

    m.insert(
        "sephardic",
        Genre {
            name: "sephardic".into(),
            description: "Sephardic Ladino song traditions of the Iberian Jewish \
                          diaspora: romansas, kantigas; modal melodies coloured \
                          by Mediterranean maqam influence."
                .into(),
            pitch: axis("phrygian", pitch_recipe),
            form: axis("strophic", form_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "roma_balkan",
        Genre {
            name: "roma_balkan".into(),
            description: "Romani Balkan brass / čalga traditions (Bulgaria, \
                          North Macedonia, Romania): aksak meters and ornamented \
                          modal lines."
                .into(),
            pitch: axis("harmonic_minor", pitch_recipe),
            rhythm: axis("aksak_9_8", rhythm_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "appalachian_oldtime",
        Genre {
            name: "appalachian_oldtime".into(),
            description: "Appalachian old-time: fiddle-and-banjo tradition of the \
                          Southern US; modal-leaning, square-dance functional."
                .into(),
            pitch: axis("dorian", pitch_recipe),
            rhythm: axis("western_44", rhythm_recipe),
            form: axis("strophic", form_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "bluegrass",
        Genre {
            name: "bluegrass".into(),
            description: "Bluegrass: post-Bill-Monroe formalisation of \
                          Appalachian string-band music with virtuosic breaks; \
                          Scruggs three-finger banjo; high-lonesome vocal."
                .into(),
            pitch: axis("diatonic_major", pitch_recipe),
            rhythm: axis("western_44", rhythm_recipe),
            form: axis("aaba_song", form_recipe),
            refines: names(&["appalachian_oldtime"]),
            parameter_bindings: tempo_binding(150.0, 4),
            ..Genre::default()
        },
    );

    m.insert(
        "delta_blues",
        Genre {
            name: "delta_blues".into(),
            description: "Delta blues: Mississippi-origin solo guitar-and-vocal \
                          tradition (Charley Patton, Son House, Robert Johnson) \
                          built on the blues scale and 12-bar cycle."
                .into(),
            pitch: axis("blues_scale", pitch_recipe),
            rhythm: axis("twelve_eight_blues", rhythm_recipe),
            form: axis("twelve_bar_blues", form_recipe),
            motif: axis("riff_phrase", motif_recipe),
            references: names(&["Wald 2004, Escaping the Delta"]),
            ..Genre::default()
        },
    );

    m.insert(
        "chicago_blues",
        Genre {
            name: "chicago_blues".into(),
            description: "Chicago blues: electrified post-war evolution of the \
                          Delta tradition (Muddy Waters, Howlin' Wolf, Chess \
                          Records); shuffle feel, harmonica + electric guitar."
                .into(),
            pitch: axis("blues_scale", pitch_recipe),
            form: axis("twelve_bar_blues", form_recipe),
            groove: axis("shuffle", groove_recipe),
            refines: names(&["delta_blues"]),
            ..Genre::default()
        },
    );

    m.insert(
        "modal_jazz",
        Genre {
            name: "modal_jazz".into(),
            description: "Modal jazz: post-Kind-of-Blue practice of static modal \
                          harmony over extended forms (Miles Davis, John \
                          Coltrane, Bill Evans)."
                .into(),
            pitch: axis("dorian", pitch_recipe),
            rhythm: axis("swing_classic", rhythm_recipe),
            form: axis("aaba_song", form_recipe),
            refines: names(&["western_12tet"]),
            parameter_bindings: tempo_binding(130.0, 4),
            ..Genre::default()
        },
    );

    m.insert(
        "third_stream",
        Genre {
            name: "third_stream".into(),
            description: "Third stream (Gunther Schuller): self-aware fusion of \
                          jazz improvisation and Western art-music structure."
                .into(),
            refines: names(&["modal_jazz", "western_modern"]),
            ..Genre::default()
        },
    );
}

// ---------------------------------------------------------------------------
// Phase 4: mid-tree genres (anchors of major families)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_lines)]
fn register_mid_tree_genres(m: &mut HashMap<&'static str, Genre>) {
    // ---- Jamaican / dub family --------------------------------------------
    m.insert(
        "ska",
        Genre {
            name: "ska".into(),
            description: "Jamaican ska: pre-rocksteady 1960s style with \
                          off-beat horn-and-guitar 'skank' over walking bass."
                .into(),
            rhythm: axis("western_44", rhythm_recipe),
            form: axis("aaba_song", form_recipe),
            parameter_bindings: tempo_binding(140.0, 4),
            refines: names(&["western_12tet"]),
            ..Genre::default()
        },
    );
    m.insert(
        "rocksteady",
        Genre {
            name: "rocksteady".into(),
            description: "Rocksteady: slower, more soulful evolution of ska \
                          (Alton Ellis era), 1966-1968; basslines move to the \
                          foreground."
                .into(),
            rhythm: axis("western_44", rhythm_recipe),
            parameter_bindings: tempo_binding(80.0, 4),
            refines: names(&["ska"]),
            ..Genre::default()
        },
    );
    m.insert(
        "roots_reggae",
        Genre {
            name: "roots_reggae".into(),
            description: "Roots reggae: Rastafari-aligned 1970s reggae (Bob \
                          Marley, Burning Spear, Black Uhuru) over the one-drop \
                          riddim with skanking guitar."
                .into(),
            rhythm: axis("one_drop", rhythm_recipe),
            interaction: axis("dub_send_mute", interaction_recipe),
            parameter_bindings: tempo_binding(72.0, 4),
            refines: names(&["rocksteady"]),
            ..Genre::default()
        },
    );
    m.insert(
        "dub",
        Genre {
            name: "dub".into(),
            description: "Dub: mixing-board music developed by King Tubby, Lee \
                          Perry, and Scientist; strips a riddim to bass-and-drum \
                          and re-introduces fragments through tape echo / spring \
                          reverb / EQ filtering."
                .into(),
            rhythm: axis("one_drop", rhythm_recipe),
            form: axis("dub_version", form_recipe),
            space: axis("dub_plate_reverb", space_recipe),
            interaction: axis("dub_send_mute", interaction_recipe),
            control: axis("dub_delay_feedback", control_recipe),
            parameter_bindings: tempo_binding(72.0, 4),
            refines: names(&["roots_reggae"]),
            references: names(&[
                "Veal 2007, Dub: Soundscapes and Shattered Songs in Jamaican Reggae",
            ]),
            ..Genre::default()
        },
    );
    m.insert(
        "dancehall",
        Genre {
            name: "dancehall".into(),
            description: "Dancehall: digital-era Jamaican voicing tradition \
                          (Sleng Teng riddim onward, 1985); chatting toasters \
                          over computerised riddims."
                .into(),
            rhythm: axis("dembow", rhythm_recipe),
            parameter_bindings: tempo_binding(94.0, 4),
            refines: names(&["roots_reggae"]),
            ..Genre::default()
        },
    );
    m.insert(
        "ragga",
        Genre {
            name: "ragga".into(),
            description: "Ragga: digital dancehall variant (Shabba Ranks era) \
                          with hard syncopation; ancestor of jungle vocal samples."
                .into(),
            refines: names(&["dancehall"]),
            ..Genre::default()
        },
    );

    // ---- House family ------------------------------------------------------
    m.insert(
        "disco",
        Genre {
            name: "disco".into(),
            description: "Disco: post-1973 dance music with four-on-the-floor \
                          kick, 16-note hi-hat, string-and-horn arrangements \
                          (Gamble & Huff, Salsoul, Studio 54)."
                .into(),
            rhythm: axis("four_on_floor", rhythm_recipe),
            interaction: axis("pocket_layer", interaction_recipe),
            parameter_bindings: tempo_binding(120.0, 4),
            refines: names(&["western_12tet"]),
            ..Genre::default()
        },
    );
    m.insert(
        "house",
        Genre {
            name: "house".into(),
            description: "House: Chicago Warehouse-era dance music (Frankie \
                          Knuckles, Ron Hardy, Trax Records); four-on-the-floor \
                          drum machine over disco-derived bass / pad."
                .into(),
            rhythm: axis("four_on_floor", rhythm_recipe),
            timbre: axis("tr_909", timbre_recipe),
            interaction: axis("sidechain_under_kick", interaction_recipe),
            groove: axis("strict_grid", groove_recipe),
            parameter_bindings: tempo_binding(124.0, 4),
            interaction_recipes: names(&["kick_bass_pocket", "sidechain_under_kick"]),
            refines: names(&["disco"]),
            references: names(&["Reynolds 1998, Energy Flash"]),
            ..Genre::default()
        },
    );
    m.insert(
        "chicago_house",
        Genre {
            name: "chicago_house".into(),
            description: "Chicago house: the original Trax / DJ International \
                          aesthetic (Larry Heard, Marshall Jefferson, Jamie \
                          Principle); raw 909 + 303 + Juno textures."
                .into(),
            timbre: axis("tr_909", timbre_recipe),
            refines: names(&["house"]),
            ..Genre::default()
        },
    );
    m.insert(
        "deep_house",
        Genre {
            name: "deep_house".into(),
            description: "Deep house: jazz-and-soul-inflected branch (Larry \
                          Heard / Mr. Fingers, Kerri Chandler); warm pads, \
                          Rhodes chords, restrained tempo."
                .into(),
            timbre: axis("tape_saturated_pad", timbre_recipe),
            space: axis("stadium_reverb", space_recipe),
            groove: axis("deep_house_pocket", groove_recipe),
            parameter_bindings: tempo_binding(122.0, 4),
            refines: names(&["chicago_house"]),
            ..Genre::default()
        },
    );
    m.insert(
        "garage",
        Genre {
            name: "garage".into(),
            description: "New York garage: Larry Levan / Paradise Garage \
                          lineage; gospel-vocal-led, swung disco-house pocket."
                .into(),
            groove: axis("garage_swing", groove_recipe),
            refines: names(&["house"]),
            ..Genre::default()
        },
    );

    // ---- Techno family -----------------------------------------------------
    m.insert(
        "detroit_techno",
        Genre {
            name: "detroit_techno".into(),
            description: "Detroit techno (Juan Atkins, Derrick May, Kevin \
                          Saunderson, Underground Resistance, Carl Craig): \
                          Afrofuturist machine-funk synthesis of European \
                          electronic music with Chicago house aesthetics."
                .into(),
            timbre: axis("tr_909", timbre_recipe),
            parameter_bindings: tempo_binding(128.0, 4),
            refines: names(&["techno"]),
            references: names(&["Sicko 2010, Techno Rebels"]),
            ..Genre::default()
        },
    );
    m.insert(
        "berlin_techno",
        Genre {
            name: "berlin_techno".into(),
            description: "Berlin techno: post-Wall warehouse aesthetic developed \
                          at Tresor, Berghain, and Hard Wax; harder, longer, \
                          more industrial than its Detroit progenitor."
                .into(),
            timbre: axis("tr_909", timbre_recipe),
            parameter_bindings: tempo_binding(132.0, 4),
            refines: names(&["detroit_techno"]),
            references: names(&["Denk & von Thülen 2014, Der Klang der Familie"]),
            ..Genre::default()
        },
    );
    m.insert(
        "minimal_techno",
        Genre {
            name: "minimal_techno".into(),
            description: "Minimal techno: Plastikman / Robert Hood / Mike Ink \
                          reduction of techno to a few looping micro-elements; \
                          attention shifts to micro-variation."
                .into(),
            parameter_bindings: tempo_binding(128.0, 4),
            refines: names(&["techno", "minimalism_processual"]),
            ..Genre::default()
        },
    );
    m.insert(
        "acid_techno",
        Genre {
            name: "acid_techno".into(),
            description: "Acid techno: Phuture / Hardfloor lineage; foregrounds \
                          the TB-303 resonant filter sweep as primary voice."
                .into(),
            timbre: axis("tb_303_acid", timbre_recipe),
            control: axis("acid_filter_sweep", control_recipe),
            parameter_bindings: tempo_binding(135.0, 4),
            refines: names(&["techno"]),
            ..Genre::default()
        },
    );
    m.insert(
        "industrial_techno",
        Genre {
            name: "industrial_techno".into(),
            description: "Industrial techno: distorted, percussion-heavy mutation \
                          (Surgeon, Regis, Ancient Methods, Perc); descends from \
                          both Birmingham techno and EBM / power-electronics."
                .into(),
            timbre: axis("gabber_kick", timbre_recipe),
            parameter_bindings: tempo_binding(135.0, 4),
            refines: names(&["berlin_techno"]),
            ..Genre::default()
        },
    );

    // ---- Drum and bass / jungle / dubstep ---------------------------------
    m.insert(
        "breakbeat",
        Genre {
            name: "breakbeat".into(),
            description: "Breakbeat: any UK / US dance style built on sampled \
                          funk break loops rather than four-on-the-floor."
                .into(),
            rhythm: axis("breakbeat_amen", rhythm_recipe),
            motif: axis("breakbeat_chop", motif_recipe),
            timbre: axis("amen_break_chop", timbre_recipe),
            parameter_bindings: tempo_binding(135.0, 4),
            refines: names(&["western_12tet"]),
            ..Genre::default()
        },
    );
    m.insert(
        "jungle",
        Genre {
            name: "jungle".into(),
            description: "Jungle: hardcore-continuum UK style (1992-1995); \
                          ragga vocal samples, chopped Amen breaks, sub-bass at \
                          160-180 BPM."
                .into(),
            rhythm: axis("breakbeat_amen", rhythm_recipe),
            motif: axis("breakbeat_chop", motif_recipe),
            timbre: axis("reese_bass", timbre_recipe),
            parameter_bindings: tempo_binding(168.0, 4),
            refines: names(&["breakbeat", "ragga"]),
            references: names(&["Reynolds 1998, Energy Flash"]),
            ..Genre::default()
        },
    );
    m.insert(
        "drum_and_bass",
        Genre {
            name: "drum_and_bass".into(),
            description: "Drum and bass: jungle's tighter, technologically-\
                          smoothed descendant (1996 onward); 174 BPM standard."
                .into(),
            rhythm: axis("breakbeat_amen", rhythm_recipe),
            timbre: axis("reese_bass", timbre_recipe),
            parameter_bindings: tempo_binding(174.0, 4),
            refines: names(&["jungle"]),
            ..Genre::default()
        },
    );
    m.insert(
        "dubstep",
        Genre {
            name: "dubstep".into(),
            description: "Dubstep: South-London 2-step / garage descendant \
                          (Croydon scene, FWD>>, DMZ); halftime feel with deep \
                          sub-bass and wobble (Skream, Mala, Coki, Loefah)."
                .into(),
            rhythm: axis("dubstep_140", rhythm_recipe),
            space: axis("dub_plate_reverb", space_recipe),
            parameter_bindings: tempo_binding(140.0, 4),
            refines: names(&["dub", "two_step"]),
            ..Genre::default()
        },
    );

    // ---- Hip-hop family ---------------------------------------------------
    m.insert(
        "hip_hop",
        Genre {
            name: "hip_hop".into(),
            description: "Hip-hop: Bronx-born MC-and-DJ tradition; sampled \
                          breakbeat foundation with rapped vocal as lead."
                .into(),
            rhythm: axis("boom_bap", rhythm_recipe),
            motif: axis("breakbeat_chop", motif_recipe),
            refines: names(&["western_12tet"]),
            parameter_bindings: tempo_binding(90.0, 4),
            ..Genre::default()
        },
    );
    m.insert(
        "boom_bap",
        Genre {
            name: "boom_bap".into(),
            description: "Boom bap: golden-age East Coast hip-hop production \
                          aesthetic (DJ Premier, Pete Rock, Large Professor); \
                          SP-1200 / MPC-driven kick-snare."
                .into(),
            timbre: axis("sp1200_lofi", timbre_recipe),
            groove: axis("boom_bap_pocket", groove_recipe),
            refines: names(&["hip_hop"]),
            ..Genre::default()
        },
    );
    m.insert(
        "trap",
        Genre {
            name: "trap".into(),
            description: "Trap: Atlanta-rooted Southern hip-hop style \
                          (Three 6 Mafia / T.I. / Gucci Mane / Lex Luger); 808 \
                          sub-bass and hi-hat triplet rolls."
                .into(),
            rhythm: axis("trap_atl", rhythm_recipe),
            timbre: axis("tr_808", timbre_recipe),
            parameter_bindings: tempo_binding(140.0, 4),
            refines: names(&["hip_hop"]),
            ..Genre::default()
        },
    );

    // ---- IDM / glitch / noise ---------------------------------------------
    m.insert(
        "idm",
        Genre {
            name: "idm".into(),
            description: "Intelligent dance music: Warp-era abstract electronica \
                          (Aphex Twin, Autechre, Boards of Canada, Squarepusher) \
                          foregrounding compositional novelty over dancefloor \
                          function."
                .into(),
            control: axis("brownian", control_recipe),
            refines: names(&["techno", "breakbeat"]),
            ..Genre::default()
        },
    );
    m.insert(
        "glitch",
        Genre {
            name: "glitch".into(),
            description: "Glitch: late-90s electronic music foregrounding \
                          digital artefacts as material (Oval, Pan Sonic, \
                          Alva Noto)."
                .into(),
            timbre: axis("granular_cloud", timbre_recipe),
            refines: names(&["idm"]),
            ..Genre::default()
        },
    );
    m.insert(
        "noise",
        Genre {
            name: "noise".into(),
            description: "Noise music: extreme high-amplitude broadband sound as \
                          primary material; lineage from Russolo through Merzbow."
                .into(),
            timbre: axis("granular_cloud", timbre_recipe),
            interaction: axis("free", interaction_recipe),
            refines: names(&["concrete_schaeffer"]),
            ..Genre::default()
        },
    );

    // ---- Rock-fusion family -----------------------------------------------
    m.insert(
        "krautrock",
        Genre {
            name: "krautrock".into(),
            description: "Krautrock: West-German 1968-1977 experimental rock \
                          (Can, Neu!, Kraftwerk, Faust, Cluster); motorik pulse \
                          and modular-synth ostinati."
                .into(),
            rhythm: axis("four_on_floor", rhythm_recipe),
            interaction: axis("hocket", interaction_recipe),
            parameter_bindings: tempo_binding(124.0, 4),
            refines: names(&["western_12tet"]),
            ..Genre::default()
        },
    );
    m.insert(
        "post_rock",
        Genre {
            name: "post_rock".into(),
            description: "Post-rock: rock instrumentation reorganised for \
                          extended, often-cinematic texture (Talk Talk, Slint, \
                          Mogwai, Godspeed You! Black Emperor)."
                .into(),
            form: axis("sectional_ambient", form_recipe),
            space: axis("stadium_reverb", space_recipe),
            refines: names(&["krautrock", "ambient"]),
            ..Genre::default()
        },
    );
    m.insert(
        "shoegaze",
        Genre {
            name: "shoegaze".into(),
            description: "Shoegaze: dense-pedalboard guitar rock with submerged \
                          vocals (My Bloody Valentine, Slowdive, Ride)."
                .into(),
            timbre: axis("subtractive_synth", timbre_recipe),
            space: axis("vast_wash", space_recipe),
            refines: names(&["western_12tet"]),
            ..Genre::default()
        },
    );
    m.insert(
        "dreampop",
        Genre {
            name: "dreampop".into(),
            description: "Dream pop: ethereal post-punk pop (Cocteau Twins, \
                          Mazzy Star, Beach House); sibling style to shoegaze, \
                          more song-form, less wall-of-distortion."
                .into(),
            space: axis("stadium_reverb", space_recipe),
            refines: names(&["shoegaze"]),
            ..Genre::default()
        },
    );
    m.insert(
        "math_rock",
        Genre {
            name: "math_rock".into(),
            description: "Math rock: post-hardcore lineage built on \
                          additive / odd meters (Slint, Don Caballero, Battles)."
                .into(),
            rhythm: axis("aksak_7_8", rhythm_recipe),
            refines: names(&["post_rock"]),
            ..Genre::default()
        },
    );
    m.insert(
        "slowcore",
        Genre {
            name: "slowcore".into(),
            description: "Slowcore: minimal, slow indie rock (Codeine, Low, Red \
                          House Painters); long silences and sparse texture as \
                          primary material."
                .into(),
            groove: axis("free_rubato", groove_recipe),
            parameter_bindings: tempo_binding(58.0, 4),
            refines: names(&["western_12tet"]),
            ..Genre::default()
        },
    );

    // ---- Synthwave / vaporwave / hauntology -------------------------------
    m.insert(
        "synthwave",
        Genre {
            name: "synthwave".into(),
            description: "Synthwave: 2010s revivalist 1980s-aesthetic instrumental \
                          electronic (Kavinsky, Com Truise); gated reverb drums \
                          and supersaw / DX7 leads."
                .into(),
            timbre: axis("supersaw", timbre_recipe),
            space: axis("gated_reverb", space_recipe),
            parameter_bindings: tempo_binding(85.0, 4),
            refines: names(&["western_12tet"]),
            ..Genre::default()
        },
    );
    m.insert(
        "vaporwave",
        Genre {
            name: "vaporwave".into(),
            description: "Vaporwave: 2010s online microgenre built on chopped + \
                          screwed loops of corporate / muzak source material \
                          (Macintosh Plus, Vektroid, James Ferraro)."
                .into(),
            motif: axis("vocal_chop", motif_recipe),
            timbre: axis("vinyl_crackle", timbre_recipe),
            space: axis("vast_wash", space_recipe),
            parameter_bindings: tempo_binding(70.0, 4),
            refines: names(&["ambient"]),
            ..Genre::default()
        },
    );
    m.insert(
        "hauntology",
        Genre {
            name: "hauntology".into(),
            description: "Hauntology: Ghost Box / Mordant Music aesthetic of \
                          half-remembered library-music nostalgia; Mark Fisher's \
                          'lost futures'."
                .into(),
            timbre: axis("mellotron_tape", timbre_recipe),
            space: axis("vast_wash", space_recipe),
            refines: names(&["ambient", "vaporwave"]),
            references: names(&["Fisher 2014, Ghosts of My Life"]),
            ..Genre::default()
        },
    );

    // ---- Hardcore / gabber ------------------------------------------------
    m.insert(
        "hardcore_techno",
        Genre {
            name: "hardcore_techno".into(),
            description: "Hardcore techno: Rotterdam / Frankfurt fast harder \
                          1991-onward branch of techno; distorted kick drums."
                .into(),
            timbre: axis("gabber_kick", timbre_recipe),
            parameter_bindings: tempo_binding(160.0, 4),
            refines: names(&["techno"]),
            ..Genre::default()
        },
    );
    m.insert(
        "gabber",
        Genre {
            name: "gabber".into(),
            description: "Gabber: Rotterdam (Thunderdome) hardcore style; \
                          pitched-up distorted 909 kicks at 180+ BPM."
                .into(),
            timbre: axis("gabber_kick", timbre_recipe),
            parameter_bindings: tempo_binding(180.0, 4),
            refines: names(&["hardcore_techno"]),
            ..Genre::default()
        },
    );
    m.insert(
        "hardstyle",
        Genre {
            name: "hardstyle".into(),
            description: "Hardstyle: Dutch hardcore-trance hybrid with reversed \
                          'reverse bass' under stomping kick (Headhunterz, \
                          Showtek, Brennan Heart)."
                .into(),
            timbre: axis("gabber_kick", timbre_recipe),
            parameter_bindings: tempo_binding(150.0, 4),
            refines: names(&["hardcore_techno"]),
            ..Genre::default()
        },
    );

    // ---- Garage continuum -------------------------------------------------
    m.insert(
        "uk_garage",
        Genre {
            name: "uk_garage".into(),
            description: "UK garage: London late-1990s evolution of NY garage; \
                          swung sixteenths over 2-step kick patterns."
                .into(),
            rhythm: axis("two_step_garage", rhythm_recipe),
            groove: axis("garage_swing", groove_recipe),
            parameter_bindings: tempo_binding(130.0, 4),
            refines: names(&["garage"]),
            ..Genre::default()
        },
    );
    m.insert(
        "two_step",
        Genre {
            name: "two_step".into(),
            description: "2-step: UKG sub-style (Artful Dodger, MJ Cole) with \
                          syncopated kick avoiding beats 2 and 4."
                .into(),
            refines: names(&["uk_garage"]),
            ..Genre::default()
        },
    );

    // ---- Ambient lineage --------------------------------------------------
    m.insert(
        "ambient_eno",
        Genre {
            name: "ambient_eno".into(),
            description: "Ambient (Eno tradition): post-Music for Airports \
                          generative, listener-foregrounded environmental music."
                .into(),
            form: axis("ambient_drift", form_recipe),
            space: axis("vast_wash", space_recipe),
            refines: names(&["ambient", "generative"]),
            references: names(&["Eno 1978, sleeve notes to Music for Airports"]),
            ..Genre::default()
        },
    );

    // ---- Modern classical sub-traditions ----------------------------------
    m.insert(
        "new_complexity",
        Genre {
            name: "new_complexity".into(),
            description: "New complexity (Ferneyhough, Finnissy, Barrett): \
                          notation-driven extreme rhythmic / timbral specificity."
                .into(),
            rhythm: axis("polymetric_4v3", rhythm_recipe),
            refines: names(&["western_modern"]),
            ..Genre::default()
        },
    );
    m.insert(
        "post_minimalism",
        Genre {
            name: "post_minimalism".into(),
            description: "Post-minimalism (Adams, Andriessen, late Reich): \
                          minimalist methods absorbed into harmonically richer, \
                          large-scale tonal forms."
                .into(),
            refines: names(&["minimalism_processual", "western_modern"]),
            ..Genre::default()
        },
    );
}

// ---------------------------------------------------------------------------
// Phase 5: microgenres (fine-grained sub-styles, often multi-parent)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_lines)]
fn register_microgenres(m: &mut HashMap<&'static str, Genre>) {
    // ---- ambient microgenres ---------------------------------------------
    m.insert(
        "dark_ambient",
        Genre {
            name: "dark_ambient".into(),
            description: "Dark ambient: low-register, dread-tonal ambient \
                          (Lustmord, Thomas Köner, Deathprod)."
                .into(),
            timbre: axis("granular_cloud", timbre_recipe),
            space: axis("vast_wash", space_recipe),
            refines: names(&["ambient", "drone"]),
            ..Genre::default()
        },
    );
    m.insert(
        "isolationist",
        Genre {
            name: "isolationist".into(),
            description: "Isolationist ambient: Virgin Ambient 4 era introverted \
                          dark variant (Final, Scorn, Main); coined by Kevin \
                          Martin."
                .into(),
            refines: names(&["dark_ambient"]),
            ..Genre::default()
        },
    );
    m.insert(
        "generative_ambient",
        Genre {
            name: "generative_ambient".into(),
            description: "Generative ambient: ambient produced by ongoing rule / \
                          chance processes rather than fixed compositions."
                .into(),
            refines: names(&["ambient_eno"]),
            ..Genre::default()
        },
    );
    m.insert(
        "kankyo_ongaku",
        Genre {
            name: "kankyo_ongaku".into(),
            description: "Kankyō ongaku: 1980s Japanese environmental music \
                          (Hiroshi Yoshimura, Satoshi Ashikawa, Inoyama Land); \
                          pastoral synth-and-field pieces."
                .into(),
            timbre: axis("kankyo_field", timbre_recipe),
            refines: names(&["ambient_eno"]),
            references: names(&["Light in the Attic 2019, Kankyō Ongaku compilation"]),
            ..Genre::default()
        },
    );
    m.insert(
        "fourth_world",
        Genre {
            name: "fourth_world".into(),
            description: "Fourth world: Jon Hassell's hybrid of trumpet, \
                          electronics, and globally-sampled traditions; \
                          'coffee-coloured classical of the future'."
                .into(),
            refines: names(&["ambient_eno", "ambient_techno"]),
            references: names(&["Hassell & Eno 1980, Fourth World Vol. 1: Possible Musics"]),
            ..Genre::default()
        },
    );
    m.insert(
        "ambient_dub",
        Genre {
            name: "ambient_dub".into(),
            description: "Ambient dub: dub-derived space / delay aesthetics \
                          stretched across an ambient form (Bill Laswell, \
                          Pole, Rhythm & Sound)."
                .into(),
            refines: names(&["ambient", "dub"]),
            ..Genre::default()
        },
    );

    // ---- techno microgenres ----------------------------------------------
    m.insert(
        "dub_techno",
        Genre {
            name: "dub_techno".into(),
            description: "Dub techno: Basic Channel / Chain Reaction \
                          aesthetic (Maurizio, Porter Ricks, Vladislav Delay); \
                          tape-saturated chord stabs over hypnotic 4/4."
                .into(),
            timbre: axis("tape_saturated_pad", timbre_recipe),
            space: axis("dub_plate_reverb", space_recipe),
            groove: axis("dub_techno_drift", groove_recipe),
            parameter_bindings: tempo_binding(120.0, 4),
            refines: names(&["dub", "minimal_techno"]),
            ..Genre::default()
        },
    );
    m.insert(
        "peak_time_techno",
        Genre {
            name: "peak_time_techno".into(),
            description: "Peak-time techno: maximal floor-payoff modern techno \
                          (Adam Beyer, Charlotte de Witte) optimised for the \
                          centre of a long DJ set."
                .into(),
            parameter_bindings: tempo_binding(132.0, 4),
            refines: names(&["berlin_techno"]),
            ..Genre::default()
        },
    );
    m.insert(
        "hypnotic_techno",
        Genre {
            name: "hypnotic_techno".into(),
            description: "Hypnotic techno: slowly-modulating loop-based techno \
                          (Donato Dozzy, Voices from the Lake, Polar Inertia)."
                .into(),
            control: axis("stochastic_drift_slow", control_recipe),
            refines: names(&["minimal_techno"]),
            ..Genre::default()
        },
    );
    m.insert(
        "electro_techno",
        Genre {
            name: "electro_techno".into(),
            description: "Electro / electro-techno: Kraftwerk + Bambaataa \
                          lineage of broken-pattern electro fused with techno \
                          (Drexciya, Anthony Rother, DMX Krew)."
                .into(),
            rhythm: axis("breakbeat_amen", rhythm_recipe),
            timbre: axis("tr_808", timbre_recipe),
            parameter_bindings: tempo_binding(130.0, 4),
            refines: names(&["techno", "krautrock"]),
            ..Genre::default()
        },
    );
    m.insert(
        "schranz",
        Genre {
            name: "schranz".into(),
            description: "Schranz: hard, fast loop-based techno (Chris Liebing, \
                          Boris S.) extending industrial techno toward gabber \
                          velocity."
                .into(),
            parameter_bindings: tempo_binding(150.0, 4),
            refines: names(&["industrial_techno"]),
            ..Genre::default()
        },
    );
    m.insert(
        "tribal_techno",
        Genre {
            name: "tribal_techno".into(),
            description: "Tribal techno: percussion-foregrounded variant \
                          (Fabric Underground, Mihalis Safras); congas / \
                          shekere over a 4/4 spine."
                .into(),
            interaction: axis("call_response", interaction_recipe),
            refines: names(&["techno", "west_african_sabar"]),
            ..Genre::default()
        },
    );
    m.insert(
        "hard_techno",
        Genre {
            name: "hard_techno".into(),
            description: "Hard techno: revivalist 2020s scene (Sara Landry, \
                          Hector Oaks); aggressive kicks at 145-160 BPM."
                .into(),
            parameter_bindings: tempo_binding(150.0, 4),
            refines: names(&["industrial_techno"]),
            ..Genre::default()
        },
    );

    // ---- house microgenres -----------------------------------------------
    m.insert(
        "soulful_house",
        Genre {
            name: "soulful_house".into(),
            description: "Soulful house: gospel-vocal-led deep house (Masters \
                          at Work, Louie Vega, Frankie Feliciano)."
                .into(),
            refines: names(&["deep_house"]),
            ..Genre::default()
        },
    );
    m.insert(
        "tech_house",
        Genre {
            name: "tech_house".into(),
            description: "Tech house: minimalist-techno meets house pocket \
                          (Mr. C, Terry Francis lineage); the dominant 2010s \
                          big-tent club style."
                .into(),
            refines: names(&["minimal_techno", "house"]),
            ..Genre::default()
        },
    );
    m.insert(
        "microhouse",
        Genre {
            name: "microhouse".into(),
            description: "Microhouse: Perlon / Kompakt clicks-and-cuts house \
                          (Akufen, Matthew Herbert, Ricardo Villalobos)."
                .into(),
            refines: names(&["minimal_techno", "deep_house"]),
            ..Genre::default()
        },
    );
    m.insert(
        "french_touch",
        Genre {
            name: "french_touch".into(),
            description: "French touch: filter-disco Parisian house (Daft Punk, \
                          Cassius, Modjo, Étienne de Crécy); compressed phaser \
                          loops cut from disco / funk records."
                .into(),
            timbre: axis("vinyl_crackle", timbre_recipe),
            refines: names(&["house", "disco"]),
            ..Genre::default()
        },
    );
    m.insert(
        "ghetto_house",
        Genre {
            name: "ghetto_house".into(),
            description: "Ghetto house: Dance Mania-era stripped-down Chicago \
                          style (DJ Funk, DJ Deeon); raw, fast, sexually-\
                          explicit chants."
                .into(),
            parameter_bindings: tempo_binding(140.0, 4),
            refines: names(&["chicago_house"]),
            ..Genre::default()
        },
    );
    m.insert(
        "lofi_house",
        Genre {
            name: "lofi_house".into(),
            description: "Lo-fi house: 2015-era cassette-aesthetic deep house \
                          (DJ Boring, Ross from Friends, Mall Grab)."
                .into(),
            timbre: axis("vinyl_crackle", timbre_recipe),
            refines: names(&["deep_house"]),
            ..Genre::default()
        },
    );
    m.insert(
        "outsider_house",
        Genre {
            name: "outsider_house".into(),
            description: "Outsider house: L.I.E.S. / The Trilogy Tapes scene \
                          (Ron Morelli, Vereker, Willie Burns); raw analog \
                          house refracted through noise / industrial."
                .into(),
            refines: names(&["chicago_house", "noise"]),
            ..Genre::default()
        },
    );

    // ---- garage microgenres ----------------------------------------------
    m.insert(
        "speed_garage",
        Genre {
            name: "speed_garage".into(),
            description: "Speed garage: Armand Van Helden / Double 99 era; \
                          jungle bass weight at house tempo."
                .into(),
            refines: names(&["uk_garage", "jungle"]),
            ..Genre::default()
        },
    );
    m.insert(
        "future_garage",
        Genre {
            name: "future_garage".into(),
            description: "Future garage: post-dubstep introspective 2-step \
                          (Burial, Synkro); melancholic, vinyl-textured."
                .into(),
            timbre: axis("vinyl_crackle", timbre_recipe),
            refines: names(&["two_step", "dubstep"]),
            ..Genre::default()
        },
    );

    // ---- dnb microgenres -------------------------------------------------
    m.insert(
        "intelligent_dnb",
        Genre {
            name: "intelligent_dnb".into(),
            description: "Intelligent / atmospheric dnb: Good Looking Records \
                          era (LTJ Bukem, Photek, PFM)."
                .into(),
            refines: names(&["drum_and_bass", "ambient"]),
            ..Genre::default()
        },
    );
    m.insert(
        "jump_up",
        Genre {
            name: "jump_up".into(),
            description: "Jump-up: cartoonish rave-energy dnb (DJ Hazard, Shy \
                          FX)."
                .into(),
            refines: names(&["drum_and_bass"]),
            ..Genre::default()
        },
    );
    m.insert(
        "neurofunk",
        Genre {
            name: "neurofunk".into(),
            description: "Neurofunk: Ed Rush & Optical / Noisia tech-step \
                          aesthetic; precision-engineered Reese mid-bass."
                .into(),
            timbre: axis("reese_bass", timbre_recipe),
            refines: names(&["drum_and_bass"]),
            ..Genre::default()
        },
    );
    m.insert(
        "liquid_funk",
        Genre {
            name: "liquid_funk".into(),
            description: "Liquid funk: melodic, vocal-foregrounded dnb (Calibre, \
                          High Contrast, Hospital Records)."
                .into(),
            refines: names(&["drum_and_bass"]),
            ..Genre::default()
        },
    );
    m.insert(
        "ragga_jungle",
        Genre {
            name: "ragga_jungle".into(),
            description: "Ragga jungle: 1994-era jungle foregrounding dancehall \
                          vocal samples (Congo Natty, Top Cat)."
                .into(),
            refines: names(&["jungle"]),
            ..Genre::default()
        },
    );
    m.insert(
        "drumfunk",
        Genre {
            name: "drumfunk".into(),
            description: "Drumfunk: chopped-break-foregrounded dnb (Paradox, \
                          Equinox); descendant of early Photek precision."
                .into(),
            refines: names(&["intelligent_dnb"]),
            ..Genre::default()
        },
    );
    m.insert(
        "halftime_dnb",
        Genre {
            name: "halftime_dnb".into(),
            description: "Halftime dnb: 174 BPM grid with kick / snare on the \
                          85-BPM half-time downbeats (Ivy Lab, Stray)."
                .into(),
            rhythm: axis("halftime", rhythm_recipe),
            groove: axis("halftime_pocket", groove_recipe),
            refines: names(&["drum_and_bass"]),
            ..Genre::default()
        },
    );
    m.insert(
        "autonomic",
        Genre {
            name: "autonomic".into(),
            description: "Autonomic: dBridge / Instra:mental scene; spacious, \
                          beatless-leaning dnb adjacent to dub techno."
                .into(),
            refines: names(&["drum_and_bass", "dub_techno"]),
            ..Genre::default()
        },
    );
    m.insert(
        "deep_dnb",
        Genre {
            name: "deep_dnb".into(),
            description: "Deep dnb: mood-foregrounded subgenre (Calibre, \
                          Lenzman); descends from both intelligent dnb and \
                          liquid funk."
                .into(),
            refines: names(&["intelligent_dnb", "liquid_funk"]),
            ..Genre::default()
        },
    );

    // ---- bass / dubstep microgenres --------------------------------------
    m.insert(
        "brostep",
        Genre {
            name: "brostep".into(),
            description: "Brostep: US dubstep mutation foregrounding mid-range \
                          'growl' synths over the 140-BPM half-time grid \
                          (Skrillex, Excision)."
                .into(),
            refines: names(&["dubstep"]),
            ..Genre::default()
        },
    );
    m.insert(
        "post_dubstep",
        Genre {
            name: "post_dubstep".into(),
            description: "Post-dubstep: 2009-onward genre-fluid descendants \
                          (James Blake, Mount Kimbie, Joy Orbison) merging \
                          dubstep with R&B / 2-step / house."
                .into(),
            refines: names(&["dubstep", "two_step"]),
            ..Genre::default()
        },
    );
    m.insert(
        "future_bass",
        Genre {
            name: "future_bass".into(),
            description: "Future bass: Flume / Wave Racer aesthetic of \
                          detuned-saw chord stabs and vocal-chop drops."
                .into(),
            motif: axis("vocal_chop", motif_recipe),
            timbre: axis("supersaw", timbre_recipe),
            parameter_bindings: tempo_binding(150.0, 4),
            refines: names(&["trap", "post_dubstep"]),
            ..Genre::default()
        },
    );
    m.insert(
        "trap_edm",
        Genre {
            name: "trap_edm".into(),
            description: "EDM trap: festival-scale white-American expansion of \
                          Atlanta trap aesthetics (Baauer, RL Grime)."
                .into(),
            refines: names(&["trap", "dubstep"]),
            ..Genre::default()
        },
    );
    m.insert(
        "uk_drill",
        Genre {
            name: "uk_drill".into(),
            description: "UK drill: London descendant of Chicago drill (67, \
                          Headie One, Central Cee); sliding 808s and \
                          off-beat hat patterns."
                .into(),
            parameter_bindings: tempo_binding(140.0, 4),
            refines: names(&["trap"]),
            ..Genre::default()
        },
    );
    m.insert(
        "chicago_drill",
        Genre {
            name: "chicago_drill".into(),
            description: "Chicago drill: original drill scene (Chief Keef, \
                          Lil Durk, Young Chop) circa 2012; trap kit at \
                          slower tempos with darker minor-mode melodies."
                .into(),
            refines: names(&["trap"]),
            ..Genre::default()
        },
    );
    m.insert(
        "jersey_club_micro",
        Genre {
            name: "jersey_club_micro".into(),
            description: "Jersey club: Newark / Brick City scene (DJ Tameil, \
                          Brick Bandits) with 5-kick bed-squeak motif."
                .into(),
            rhythm: axis("jersey_club", rhythm_recipe),
            parameter_bindings: tempo_binding(140.0, 4),
            refines: names(&["house", "trap"]),
            ..Genre::default()
        },
    );
    m.insert(
        "baltimore_club",
        Genre {
            name: "baltimore_club".into(),
            description: "Baltimore club: Rod Lee / DJ Technics scene; \
                          tresillo-influenced 130-BPM dance music with chopped \
                          gospel + breaks."
                .into(),
            refines: names(&["ghetto_house"]),
            ..Genre::default()
        },
    );
    m.insert(
        "footwork",
        Genre {
            name: "footwork".into(),
            description: "Footwork: Chicago dance-and-track scene (DJ Rashad, \
                          DJ Spinn, Traxman); 160 BPM, triplet-leaning \
                          kicks and rolling vocal samples."
                .into(),
            rhythm: axis("footwork_160", rhythm_recipe),
            groove: axis("footwork_swing", groove_recipe),
            parameter_bindings: tempo_binding(160.0, 4),
            refines: names(&["juke"]),
            ..Genre::default()
        },
    );
    m.insert(
        "juke",
        Genre {
            name: "juke".into(),
            description: "Juke: Chicago ghetto-house descendant at 155-160 BPM \
                          (DJ Deeon, RP Boo, DJ Clent); footwork's immediate \
                          ancestor."
                .into(),
            parameter_bindings: tempo_binding(160.0, 4),
            refines: names(&["ghetto_house"]),
            ..Genre::default()
        },
    );

    // ---- hardcore microgenres --------------------------------------------
    m.insert(
        "breakcore",
        Genre {
            name: "breakcore".into(),
            description: "Breakcore: extreme breakbeat editing (Venetian Snares, \
                          Aaron Spectre); descended from jungle / gabber / \
                          IDM."
                .into(),
            rhythm: axis("breakbeat_amen", rhythm_recipe),
            motif: axis("breakbeat_chop", motif_recipe),
            parameter_bindings: tempo_binding(200.0, 4),
            refines: names(&["jungle", "gabber", "idm"]),
            ..Genre::default()
        },
    );
    m.insert(
        "terrorcore",
        Genre {
            name: "terrorcore".into(),
            description: "Terrorcore: gabber's extreme-velocity branch \
                          (Manu le Malin, The DJ Producer) above 200 BPM."
                .into(),
            parameter_bindings: tempo_binding(220.0, 4),
            refines: names(&["gabber"]),
            ..Genre::default()
        },
    );
    m.insert(
        "frenchcore",
        Genre {
            name: "frenchcore".into(),
            description: "Frenchcore: French gabber tradition (Micropoint, \
                          Dr. Peacock); melodic but high-BPM."
                .into(),
            parameter_bindings: tempo_binding(200.0, 4),
            refines: names(&["gabber"]),
            ..Genre::default()
        },
    );
    m.insert(
        "happy_hardcore",
        Genre {
            name: "happy_hardcore".into(),
            description: "Happy hardcore: bright, pitched-up-vocal UK rave \
                          hardcore (Scott Brown, Hixxy); 160-180 BPM."
                .into(),
            parameter_bindings: tempo_binding(170.0, 4),
            refines: names(&["hardcore_techno"]),
            ..Genre::default()
        },
    );
    m.insert(
        "makina",
        Genre {
            name: "makina".into(),
            description: "Makina: Spanish (Catalan) hard-trance / hardcore \
                          variant; transplanted to North-East England as a \
                          regional rave style."
                .into(),
            refines: names(&["hardcore_techno"]),
            ..Genre::default()
        },
    );
    m.insert(
        "donk",
        Genre {
            name: "donk".into(),
            description: "Donk: North-English bouncy techno (Blackout Crew); \
                          characteristic 'donk' percussive synth on the offbeat."
                .into(),
            refines: names(&["happy_hardcore"]),
            ..Genre::default()
        },
    );

    // ---- breaks microgenres ----------------------------------------------
    m.insert(
        "big_beat",
        Genre {
            name: "big_beat".into(),
            description: "Big beat: late-90s breakbeat-rock (The Chemical \
                          Brothers, Fatboy Slim, The Prodigy)."
                .into(),
            refines: names(&["breakbeat"]),
            ..Genre::default()
        },
    );
    m.insert(
        "nu_skool_breaks",
        Genre {
            name: "nu_skool_breaks".into(),
            description: "Nu-skool breaks: 2000s UK breakbeat (Adam Freeland, \
                          Plump DJs) marrying broken patterns to house pulse."
                .into(),
            refines: names(&["breakbeat", "house"]),
            ..Genre::default()
        },
    );
    m.insert(
        "broken_beat",
        Genre {
            name: "broken_beat".into(),
            description: "Broken beat: West-London scene (4hero, IG Culture, \
                          Bugz in the Attic); jazz-fusion harmony over \
                          syncopated 4/4."
                .into(),
            refines: names(&["breakbeat", "house"]),
            ..Genre::default()
        },
    );

    // ---- IDM microgenres -------------------------------------------------
    m.insert(
        "microsound",
        Genre {
            name: "microsound".into(),
            description: "Microsound: post-Roads granular-synthesis aesthetic \
                          (Curtis Roads, Bernhard Günter, Ryoji Ikeda)."
                .into(),
            refines: names(&["glitch"]),
            references: names(&["Roads 2001, Microsound"]),
            ..Genre::default()
        },
    );
    m.insert(
        "clicks_and_cuts",
        Genre {
            name: "clicks_and_cuts".into(),
            description: "Clicks & cuts: Mille Plateaux-era digital-artefact \
                          aesthetic (Pole, SND, Vladislav Delay)."
                .into(),
            refines: names(&["microsound"]),
            ..Genre::default()
        },
    );
    m.insert(
        "eai",
        Genre {
            name: "eai".into(),
            description: "Electroacoustic improvisation (EAI): laptop / \
                          extended-technique improv scene (Toshimaru Nakamura, \
                          Sachiko M, Keith Rowe)."
                .into(),
            interaction: axis("free", interaction_recipe),
            timbre: axis("granular_cloud", timbre_recipe),
            refines: names(&["graphic_indeterminate", "noise"]),
            ..Genre::default()
        },
    );
    m.insert(
        "onkyo",
        Genre {
            name: "onkyo".into(),
            description: "Onkyō: Tokyo silence-foregrounded improv scene \
                          (Sachiko M, Toshimaru Nakamura, Otomo Yoshihide); \
                          near-silent textures as primary material."
                .into(),
            refines: names(&["eai"]),
            ..Genre::default()
        },
    );
    m.insert(
        "lowercase_music",
        Genre {
            name: "lowercase_music".into(),
            description: "Lowercase music: extreme-quiet sound-art (Steve \
                          Roden, Bernhard Günter)."
                .into(),
            refines: names(&["microsound", "ambient"]),
            ..Genre::default()
        },
    );
    m.insert(
        "japanoise",
        Genre {
            name: "japanoise".into(),
            description: "Japanoise: Japanese-school noise tradition (Merzbow, \
                          Hijokaidan, Incapacitants); high-density harsh \
                          electronics."
                .into(),
            refines: names(&["noise"]),
            ..Genre::default()
        },
    );
    m.insert(
        "harsh_noise_wall",
        Genre {
            name: "harsh_noise_wall".into(),
            description: "Harsh noise wall (HNW): static, near-immobile noise \
                          (Vomir, The Rita); intentional stasis as form."
                .into(),
            form: axis("drone_long_form", form_recipe),
            refines: names(&["noise"]),
            ..Genre::default()
        },
    );

    // ---- vaporwave family ------------------------------------------------
    m.insert(
        "vaporwave_mallsoft",
        Genre {
            name: "vaporwave_mallsoft".into(),
            description: "Mallsoft: vaporwave variant evoking abandoned-mall \
                          ambient (猫 シ Corp., Disconscious)."
                .into(),
            space: axis("vast_wash", space_recipe),
            refines: names(&["vaporwave"]),
            ..Genre::default()
        },
    );
    m.insert(
        "vaporwave_slushwave",
        Genre {
            name: "vaporwave_slushwave".into(),
            description: "Slushwave: extreme-slowdown vaporwave (t e l e p a t \
                          h テレパシー能力者, death's dynamic shroud.wmv)."
                .into(),
            refines: names(&["vaporwave_mallsoft"]),
            ..Genre::default()
        },
    );
    m.insert(
        "signalwave",
        Genre {
            name: "signalwave".into(),
            description: "Signalwave / broken transmission: corrupted-TV-signal \
                          vaporwave (PrismCorp Virtual Enterprises)."
                .into(),
            refines: names(&["vaporwave"]),
            ..Genre::default()
        },
    );
    m.insert(
        "hardvapour",
        Genre {
            name: "hardvapour".into(),
            description: "Hardvapour: aggressive, fast vaporwave reaction \
                          (Sandtimer, WosX); incorporates hardcore / industrial \
                          velocity."
                .into(),
            refines: names(&["vaporwave", "hardcore_techno"]),
            ..Genre::default()
        },
    );
    m.insert(
        "future_funk",
        Genre {
            name: "future_funk".into(),
            description: "Future funk: vaporwave's danceable cousin (Saint Pepsi, \
                          Yung Bae); sampled Japanese city-pop / disco at house \
                          tempo."
                .into(),
            refines: names(&["vaporwave", "french_touch"]),
            ..Genre::default()
        },
    );

    // ---- synthwave subfamily --------------------------------------------
    m.insert(
        "retrowave",
        Genre {
            name: "retrowave".into(),
            description: "Retrowave: synthwave's mainline 1980s-cinematic \
                          aesthetic (Kavinsky, Mitch Murder)."
                .into(),
            refines: names(&["synthwave"]),
            ..Genre::default()
        },
    );
    m.insert(
        "outrun",
        Genre {
            name: "outrun".into(),
            description: "Outrun: synthwave variant evoking 1986 Sega \
                          OutRun aesthetic; arcade-soundtrack lineage."
                .into(),
            refines: names(&["synthwave"]),
            ..Genre::default()
        },
    );

    // ---- hip-hop microgenres ---------------------------------------------
    m.insert(
        "jazz_rap",
        Genre {
            name: "jazz_rap".into(),
            description: "Jazz rap: A Tribe Called Quest / Native Tongues / \
                          Guru's Jazzmatazz lineage."
                .into(),
            refines: names(&["boom_bap", "modal_jazz"]),
            ..Genre::default()
        },
    );
    m.insert(
        "abstract_hip_hop",
        Genre {
            name: "abstract_hip_hop".into(),
            description: "Abstract hip-hop: cLOUDDEAD / Anticon / Quasimoto / \
                          MF DOOM left-field tradition."
                .into(),
            refines: names(&["boom_bap", "idm"]),
            ..Genre::default()
        },
    );
    m.insert(
        "conscious_hip_hop",
        Genre {
            name: "conscious_hip_hop".into(),
            description: "Conscious hip-hop: socially-and-politically engaged \
                          lyric tradition (KRS-One, Mos Def, Common, Talib \
                          Kweli)."
                .into(),
            refines: names(&["boom_bap"]),
            ..Genre::default()
        },
    );
    m.insert(
        "southern_hip_hop",
        Genre {
            name: "southern_hip_hop".into(),
            description: "Southern hip-hop: Houston (DJ Screw), Memphis (Three \
                          6 Mafia), Atlanta (Outkast); regional alternatives \
                          to East / West-Coast 1990s mainstream."
                .into(),
            refines: names(&["hip_hop"]),
            ..Genre::default()
        },
    );
    m.insert(
        "gfunk",
        Genre {
            name: "gfunk".into(),
            description: "G-funk: Dr. Dre / DJ Quik West-Coast hip-hop derived \
                          from Parliament-Funkadelic samples and synth-talkbox \
                          leads."
                .into(),
            refines: names(&["hip_hop"]),
            ..Genre::default()
        },
    );
    m.insert(
        "memphis_horrorcore",
        Genre {
            name: "memphis_horrorcore".into(),
            description: "Memphis horrorcore: Three 6 Mafia / Tommy Wright III / \
                          DJ Squeeky era; tape-distorted, occultic Southern \
                          rap aesthetic."
                .into(),
            refines: names(&["southern_hip_hop"]),
            ..Genre::default()
        },
    );

    // ---- folk fusions ----------------------------------------------------
    m.insert(
        "nu_folk",
        Genre {
            name: "nu_folk".into(),
            description: "Nu-folk: 2000s acoustic singer-songwriter revival \
                          (Iron & Wine, Sufjan Stevens, Joanna Newsom)."
                .into(),
            refines: names(&["appalachian_oldtime", "post_rock"]),
            ..Genre::default()
        },
    );
    m.insert(
        "freak_folk",
        Genre {
            name: "freak_folk".into(),
            description: "Freak folk / new weird America: Devendra Banhart, \
                          Joanna Newsom, CocoRosie; experimental folk lineage \
                          via Vashti Bunyan."
                .into(),
            refines: names(&["nu_folk", "graphic_indeterminate"]),
            ..Genre::default()
        },
    );
    m.insert(
        "drone_folk",
        Genre {
            name: "drone_folk".into(),
            description: "Drone folk: acoustic-instrumental folk extended over \
                          drone (Six Organs of Admittance, Pelt)."
                .into(),
            refines: names(&["nu_folk", "drone"]),
            ..Genre::default()
        },
    );
    m.insert(
        "electric_folk",
        Genre {
            name: "electric_folk".into(),
            description: "Electric folk: British folk rock (Fairport \
                          Convention, Steeleye Span); traditional ballads on \
                          electric instruments."
                .into(),
            refines: names(&["appalachian_oldtime", "western_12tet"]),
            ..Genre::default()
        },
    );

    // ---- rock-fusion microgenres ----------------------------------------
    m.insert(
        "blackgaze",
        Genre {
            name: "blackgaze".into(),
            description: "Blackgaze: black-metal-and-shoegaze hybrid (Alcest, \
                          Deafheaven)."
                .into(),
            refines: names(&["shoegaze"]),
            ..Genre::default()
        },
    );
}

/// Registry of every named genre.
pub static GENRES: LazyLock<HashMap<&'static str, Genre>> = LazyLock::new(build_named_genres);

/// Look up a genre by name.
pub fn genre(name: &str) -> Option<&'static Genre> {
    GENRES.get(name)
}

/// List every registered genre name in lexical order.
pub fn list_genres() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = GENRES.keys().copied().collect();
    names.sort_unstable();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genre_registry_has_expected_size() {
        // Lower-bound smoke test: 20 originals + 30 world / mid-tree +
        // 70+ microgenres. Tightening this further is brittle; we only
        // care that the library exposes a substantial graph.
        assert!(GENRES.len() >= 100, "got {} genres", GENRES.len());
    }

    #[test]
    fn dub_techno_refines_both_dub_and_minimal_techno() {
        let g = genre("dub_techno").unwrap();
        assert!(g.refines.iter().any(|p| p == "dub"));
        assert!(g.refines.iter().any(|p| p == "minimal_techno"));
    }

    #[test]
    fn every_refines_target_resolves() {
        for (name, g) in GENRES.iter() {
            for parent in &g.refines {
                assert!(
                    genre(parent).is_some(),
                    "genre `{name}` refines unknown parent `{parent}`"
                );
            }
        }
    }

    #[test]
    fn every_genre_composes_without_error() {
        use crate::compose::compose_genres;
        for name in GENRES.keys() {
            let res = compose_genres(&[*name], None, None);
            assert!(
                res.is_ok(),
                "compose failed for `{name}`: {:?}",
                res.err()
            );
        }
    }

    #[test]
    fn footwork_inherits_juke_chain() {
        // footwork -> juke -> ghetto_house -> chicago_house -> house -> disco
        let g = crate::compose::compose_genres(&["footwork"], None, None).unwrap();
        // pulls four-on-floor up via the inheritance chain or the
        // microgenre's own pinning.
        assert!(g.rhythm.is_some());
        assert!(g.groove.is_some());
    }

    #[test]
    fn western_12tet_resolves_to_concrete_axis_features() {
        let g = genre("western_12tet").unwrap();
        assert_eq!(g.pitch.as_ref().unwrap().name, "12tet");
        assert_eq!(g.rhythm.as_ref().unwrap().name, "western_44");
        assert_eq!(g.form.as_ref().unwrap().name, "sectional_pop");
        assert_eq!(g.motif.as_ref().unwrap().name, "western_pitched");
    }

    #[test]
    fn ambient_techno_only_carries_refines() {
        let g = genre("ambient_techno").unwrap();
        assert!(g.is_pure_meta());
        assert_eq!(g.refines, vec!["ambient".to_string(), "techno".to_string()]);
    }

    #[test]
    fn coleman_axis_carries_a_parameter_binding() {
        let g = genre("coleman_axis").unwrap();
        assert_eq!(
            g.parameter_bindings
                .get("project.coleman_axis_enabled")
                .and_then(serde_json::Value::as_bool),
            Some(true)
        );
    }

    #[test]
    fn list_genres_contains_default_and_is_sorted() {
        let names = list_genres();
        assert!(names.contains(&DEFAULT_GENRE));
        assert!(names.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn techno_carries_kick_bass_interaction_recipe_pointer() {
        let g = genre("techno").unwrap();
        assert!(
            g.interaction_recipes
                .iter()
                .any(|s| s == "kick_bass_pocket")
        );
    }
}
