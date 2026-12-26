//! Eingebaute Funktionen, Eingänge und Felder. Namen sind hier nur Beschriftung: Im Baum stehen
//! `BuiltinId`, `BuiltinParam` und `BuiltinField` (Regel 8).
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

macro_rules! label_enum {
    ($(#[$m:meta])* $name:ident { $($v:ident $l:literal),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum $name { $($v),* }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$v),*];
            pub fn label(self) -> &'static str {
                match self { $($name::$v => $l),* }
            }
            pub fn from_label(s: &str) -> Option<$name> {
                match s { $($l => Some($name::$v),)* _ => None }
            }
        }
    };
}

label_enum!(
    /// Eingang einer eingebauten Funktion.
    BuiltinParam {
        In "in", B "b", Faktor "factor", Um "by", Von "from", Bis "to", Elemente "items", Liste "list",
        Bedingung "condition", N "n", F "f", Saat "seed", P "p", Aus "of", Nummer "index", Art "kind",
        Grundton "root", Form "shape", Breite "width", Frequenz "freq", Zeit "time", Tor "gate",
        An "attack", Ab "decay", Halten "sustain", Kurve "curve", Start "start", Grenze "cutoff", Güte "q",
        Pegel "level", Antrieb "drive", Anzahl "count", Größe "size", Lage "position", Stimme "voice",
        Stimmen "voices", Vorgabe "default", Dann "then", Sonst "else", Felder "fields", Feld "field",
        Gruppe "group", Dauer "duration", Anteil "amount", Stärke "strength", Abstand "spacing",
        Rückgabe "feedback", Teilung "division", Durch "replacement", Punkte "points", Datei "file",
        Aufnahme "recording", Tempo "tempo", Verlauf "progress", Farbe "color", Wert "value", Tonart "key",
        K "k", A "a", Mitte "center", Release "release", Umgebung "around", Schwelle "threshold", Verhältnis "ratio", Knie "knee", Nachpegel "makeup", Seite "side", Gewinn "gain", Rate "rate", Tiefe "depth", Mix "mix", Vorlauf "delay", Stufenzahl "stages",
    }
);

label_enum!(
    /// Eingebautes Feld eines Ereignisses oder Bündels.
    BuiltinField {
        Wert "value", Stärke "strength", Beginn "start", Dauer "duration", Ende "end", Länge "length",
        Tor "gate", Verlauf "progress", Versatz "offset", Exemplar "instance", Auftakt "pickup",
    }
);

/// Wie ein Eingang gelesen wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamKind {
    Value,
    /// Ausdruck über Ereignisse: Feldnamen sind direkt sichtbar (`wo(strength > 0.5)`).
    Event,
    /// Bloßer Feldname (`binden(feld: bindung)`, `nur(akkorde, bass)`).
    FieldName,
    /// Text in Anführungszeichen (kein Muster).
    Text,
}

#[derive(Clone, Copy, Debug)]
pub struct ParamInfo {
    pub id: BuiltinParam,
    pub kind: ParamKind,
    pub optional: bool,
    pub variadic: bool,
}

#[derive(Debug)]
pub struct BuiltinInfo {
    pub id: BuiltinId,
    pub name: &'static str,
    pub params: Vec<ParamInfo>,
    /// Benannte Argumente, die keine Eingänge sind, bedeuten Felder (`mit`, `ändern`, ...).
    pub open_fields: bool,
}

impl BuiltinInfo {
    pub fn param(&self, id: BuiltinParam) -> Option<&ParamInfo> {
        self.params.iter().find(|p| p.id == id)
    }
    /// Ohne Pflichteingang: ein bloßer Name meint den Aufruf, nicht den Funktionswert.
    pub fn no_required(&self) -> bool {
        self.params.iter().all(|p| p.optional || p.variadic)
    }
}

/// Signatur: `name` Pflicht, `name?` optional, `name...` beliebig viele, Vorsatz `@` Ereignisausdruck,
/// `#` Feldname, `$` Text; ein einzelnes `..` am Ende: benannte Argumente sind Felder.
macro_rules! builtin_enum {
    ($($v:ident $name:literal $sig:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum BuiltinId { $($v),* }
        impl BuiltinId {
            pub const ALL: &'static [BuiltinId] = &[$(BuiltinId::$v),*];
            pub fn name(self) -> &'static str {
                match self { $(BuiltinId::$v => $name),* }
            }
            fn sig(self) -> &'static str {
                match self { $(BuiltinId::$v => $sig),* }
            }
        }
    };
}

builtin_enum! {
    // Operatoren (die Namen plus, minus, mal, durch sind Kettenformen derselben Bausteine)
    Add "+" "in b", Sub "-" "in b", Mul "*" "in b", Div "/" "in b", Neg "neg" "in",
    Eq "==" "in b", Ne "!=" "in b", Lt "<" "in b", Gt ">" "in b", Le "<=" "in b", Ge ">=" "in b",
    // Konstanten
    Dur "major" "", Moll "minor" "", PentatonikDur "major_pentatonic" "", PentatonikMoll "minor_pentatonic" "", Dorisch "dorian" "", Mixolydisch "mixolydian" "",
    Phrygisch "phrygian" "", Lydisch "lydian" "", Pi "pi" "", Fortschritt "progress" "", BehälterLänge "length" "", Instanz "instance" "",
    // Quellen
    Kurve "curve" "points", Folge "sequence" "list", Aufnahme "recording" "$file", Regler "knob" "default",
    Noten "notes" "items...", Anordnung "arrangement" "list", Bei "at" "time value",
    // Muster, zeitlich
    Schnell "fast" "in factor", Langsam "slow" "in factor", Versetzen "shift" "in by",
    Umkehren "reverse" "in", Ausschnitt "slice" "in from to", Stapeln "stack" "items...",
    Wo "where" "in @condition", Jede "every" "in n f", Manchmal "sometimes" "in p f seed?",
    ManchmalWeg "drop_sometimes" "in p seed?", Euklid "euclid" "k n", Schwung "swing" "in amount? division?",
    Schrittweite "step" "in duration", Vermenschlichen "humanize" "in time? strength? seed?",
    Überblenden "crossfade" "a b amount seed?", Zwischen "between" "in from to", Raster "grid" "in division? amount?",
    Binden "tie" "in #field", Abschneiden "choke" "in @group",
    // Muster, Werte
    Runden "round" "in", Bereich "range" "in from to", Mit "with" "in ..", Zufall "random" "seed",
    Rampe "ramp" "from to", Lfo "lfo" "freq shape?", Akkordlage "voice_lead" "in around?", Sonst "fallback" "in default", Wenn "if" "condition then else",
    Wählen "pick" "index of", Skala "scale" "root kind", Tonhöhe "pitch" "in key",
    // Listen und Bündel
    Summe "sum" "in", Mittel "mean" "in", Drehen "rotate" "in n",
    Länge "count" "in", Ändern "change" "in ..", Nur "only" "in #fields...", Ohne "without" "in #fields...",
    AmEnde "at_end" "in duration ..", AmAnfang "at_start" "in duration ..", Jeder "each" "in f",
    Ersetzen "replace" "in from to? replacement", Überlagern "overlay" "in b",
    // Erzeuger
    Phase "phase" "freq", Oszillator "oscillator" "freq shape", Sinus "sine" "freq",
    Säge "saw" "freq", Dreieck "triangle" "freq", Rechteck "square" "width? freq?",
    Rauschen "noise" "color? seed?", Wandern "wander" "rate? seed?",
    // Formen und Steuern
    Integral "integral" "in start?", Verzögerung "delay" "in time", Abfall "decay" "time gate?",
    Adsr "adsr" "gate attack decay sustain release", Hüllkurve "envelope" "gate curve", Auslösen "trigger" "in curve",
    Glätten "smooth" "in time start?", PegelFn "level" "in attack? decay?",
    // Filter
    Tiefpass "lowpass" "in cutoff q?", Hochpass "highpass" "in cutoff q?",
    Bandpass "bandpass" "in cutoff q?", Kerbe "notch" "in cutoff q?", Allpass "allpass" "in cutoff q?",
    Equalizer "equalizer" "in cutoff gain? q?", Tiefregal "lowshelf" "in cutoff gain q?", Hochregal "highshelf" "in cutoff gain q?",
    // Verformen
    Sättigen "saturate" "in shape? drive?", Verzerren "distort" "in drive?", Falten "fold" "in drive?",
    Begrenzen "limit" "in", Gain "gain" "in level", ZuDb "to_db" "in", Stufen "crush" "in count?", Abtastrate "resample" "in freq?",
    // Raum und Dynamik
    Hall "reverb" "in size?", Echo "echo" "in n? spacing? feedback? f?", Chor "chorus" "in rate? depth? delay? voices? mix?", Phaser "phaser" "in rate? center? depth? stages? feedback? mix?",
    Pan "pan" "in position", Breite "width" "in amount?", Kompressor "compressor" "in threshold? ratio? attack? release? knee? makeup? side?",
    // Aufnahmen
    Abspielen "play_sample" "recording decay? tempo?", Scheiben "chop" "in n", Fenster "window" "progress",
    // Brücken
    Spielen "play" "in voice? voices?", TonhöheErkennen "detect_pitch" "in",
    EinsätzeErkennen "detect_onsets" "in", Spektrum "spectrum" "in",
}

fn build() -> Vec<BuiltinInfo> {
    BuiltinId::ALL
        .iter()
        .map(|&id| {
            let mut params = vec![];
            let mut open_fields = false;
            for tok in id.sig().split_whitespace() {
                if tok == ".." {
                    open_fields = true;
                    continue;
                }
                let (mut kind, mut t) = (ParamKind::Value, tok);
                if let Some(r) = t.strip_prefix('@') {
                    kind = ParamKind::Event;
                    t = r;
                } else if let Some(r) = t.strip_prefix('#') {
                    kind = ParamKind::FieldName;
                    t = r;
                } else if let Some(r) = t.strip_prefix('$') {
                    kind = ParamKind::Text;
                    t = r;
                }
                let variadic = t.ends_with("...");
                let t = t.trim_end_matches("...");
                let optional = t.ends_with('?');
                let t = t.trim_end_matches('?');
                let pid = BuiltinParam::from_label(t).unwrap_or_else(|| panic!("Input `{t}` is missing for {id:?}"));
                params.push(ParamInfo { id: pid, kind, optional, variadic });
            }
            BuiltinInfo { id, name: id.name(), params, open_fields }
        })
        .collect()
}

pub fn info(id: BuiltinId) -> &'static BuiltinInfo {
    static T: OnceLock<Vec<BuiltinInfo>> = OnceLock::new();
    &T.get_or_init(build)[id as usize]
}

/// Name -> eingebaute Funktion, einschließlich der Kettenformen der Operatoren.
pub fn lookup(name: &str) -> Option<BuiltinId> {
    Some(match name {
        "plus" => BuiltinId::Add,
        "minus" => BuiltinId::Sub,
        "times" => BuiltinId::Mul,
        "over" => BuiltinId::Div,
        "neg" | "+" | "-" | "*" | "/" | "==" | "!=" | "<" | ">" | "<=" | ">=" => return None,
        _ => return BuiltinId::ALL.iter().copied().find(|b| b.name() == name),
    })
}

pub fn all_names() -> impl Iterator<Item = &'static str> {
    BuiltinId::ALL
        .iter()
        .map(|b| b.name())
        .filter(|n| n.chars().next().is_some_and(char::is_alphabetic))
        .chain(["plus", "minus", "times", "over"])
}

impl BuiltinId {
    /// Infix-Operator: Zeichen und Bindungsstrength (höher bindet stärker).
    pub fn infix(self) -> Option<(&'static str, u8)> {
        Some(match self {
            BuiltinId::Eq => ("==", 1),
            BuiltinId::Ne => ("!=", 1),
            BuiltinId::Lt => ("<", 1),
            BuiltinId::Gt => (">", 1),
            BuiltinId::Le => ("<=", 1),
            BuiltinId::Ge => (">=", 1),
            BuiltinId::Add => ("+", 2),
            BuiltinId::Sub => ("-", 2),
            BuiltinId::Mul => ("*", 3),
            BuiltinId::Div => ("/", 3),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_builds_and_names_are_unique() {
        for b in BuiltinId::ALL {
            let i = info(*b);
            assert_eq!(i.id, *b);
        }
        let mut names: Vec<_> = BuiltinId::ALL.iter().map(|b| b.name()).collect();
        names.sort();
        let n = names.len();
        names.dedup();
        assert_eq!(n, names.len());
    }

    #[test]
    fn lookup_aliases() {
        assert_eq!(lookup("plus"), Some(BuiltinId::Add));
        assert_eq!(lookup("lowpass"), Some(BuiltinId::Tiefpass));
        assert_eq!(lookup("lowpas"), None);
    }
}
