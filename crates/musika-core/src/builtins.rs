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
        In "in", B "b", Faktor "faktor", Um "um", Von "von", Bis "bis", Elemente "elemente", Liste "liste",
        Bedingung "bedingung", N "n", F "f", Saat "saat", P "p", Aus "aus", Nummer "nummer", Art "art",
        Grundton "grundton", Form "form", Breite "breite", Frequenz "frequenz", Zeit "zeit", Tor "tor",
        An "an", Ab "ab", Halten "halten", Kurve "kurve", Start "start", Grenze "grenze", Güte "güte",
        Pegel "pegel", Antrieb "antrieb", Anzahl "anzahl", Größe "größe", Lage "lage", Stimme "stimme",
        Stimmen "stimmen", Vorgabe "vorgabe", Dann "dann", Sonst "sonst", Felder "felder", Feld "feld",
        Gruppe "gruppe", Dauer "dauer", Anteil "anteil", Stärke "stärke", Abstand "abstand",
        Rückgabe "rückgabe", Teilung "teilung", Durch "durch", Punkte "punkte", Datei "datei",
        Aufnahme "aufnahme", Tempo "tempo", Verlauf "verlauf", Farbe "farbe", Wert "wert", Tonart "tonart",
        K "k", A "a", Mitte "mitte",
    }
);

label_enum!(
    /// Eingebautes Feld eines Ereignisses oder Bündels.
    BuiltinField {
        Wert "wert", Stärke "stärke", Beginn "beginn", Dauer "dauer", Ende "ende", Länge "länge",
        Tor "tor", Verlauf "verlauf", Versatz "versatz", Exemplar "exemplar", Auftakt "auftakt",
    }
);

/// Wie ein Eingang gelesen wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamKind {
    Value,
    /// Ausdruck über Ereignisse: Feldnamen sind direkt sichtbar (`wo(stärke > 0.5)`).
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
    Dur "dur" "", Moll "moll" "", PentatonikDur "pentatonik_dur" "", PentatonikMoll "pentatonik_moll" "", Pi "pi" "",
    // Quellen
    Kurve "kurve" "punkte", Folge "folge" "liste", Aufnahme "aufnahme" "$datei", Regler "regler" "vorgabe",
    Noten "noten" "elemente...", Anordnung "anordnung" "liste", Bei "bei" "zeit wert",
    // Muster, zeitlich
    Schnell "schnell" "in faktor", Langsam "langsam" "in faktor", Versetzen "versetzen" "in um",
    Umkehren "umkehren" "in", Ausschnitt "ausschnitt" "in von bis", Stapeln "stapeln" "elemente...",
    Wo "wo" "in @bedingung", Jede "jede" "in n f", Manchmal "manchmal" "in p f saat?",
    ManchmalWeg "manchmal_weg" "in p saat?", Euklid "euklid" "k n", Schwung "schwung" "in anteil",
    Schrittweite "schrittweite" "in dauer", Vermenschlichen "vermenschlichen" "in zeit? stärke? saat?",
    Überblenden "überblenden" "a b anteil", Zwischen "zwischen" "in von bis", Raster "raster" "in teilung",
    Binden "binden" "in #feld", Abschneiden "abschneiden" "in @gruppe",
    // Muster, Werte
    Runden "runden" "in", Bereich "bereich" "in von bis", Mit "mit" "in ..", Zufall "zufall" "saat",
    Rampe "rampe" "von bis", Sonst "sonst" "in vorgabe", Wenn "wenn" "bedingung dann sonst",
    Wählen "wählen" "nummer aus", Skala "skala" "grundton art", Tonhöhe "tonhöhe" "nummer tonart",
    // Listen und Bündel
    Summe "summe" "in", Mittel "mittel" "in", Drehen "drehen" "in n", Umsortieren "umsortieren" "in nummer",
    Länge "länge" "in", Ändern "ändern" "in ..", Nur "nur" "in #felder...", Ohne "ohne" "in #felder...",
    AmEnde "am_ende" "in dauer ..", AmAnfang "am_anfang" "in dauer ..", Jeder "jeder" "in f",
    Ersetzen "ersetzen" "in ab bis durch", Überlagern "überlagern" "in b",
    // Erzeuger
    Phase "phase" "frequenz", Oszillator "oszillator" "frequenz form", Sinus "sinus" "frequenz",
    Säge "säge" "frequenz", Dreieck "dreieck" "frequenz", Rechteck "rechteck" "breite? frequenz?",
    Rauschen "rauschen" "farbe?",
    // Formen und Steuern
    Integral "integral" "in start?", Verzögerung "verzögerung" "in zeit", Abfall "abfall" "zeit tor?",
    Adsr "adsr" "tor an ab halten aus", Hüllkurve "hüllkurve" "tor kurve", Auslösen "auslösen" "in kurve",
    Glätten "glätten" "in zeit", PegelFn "pegel" "in an? ab?",
    // Filter
    Tiefpass "tiefpass" "in grenze güte?", Hochpass "hochpass" "in grenze güte?",
    Bandpass "bandpass" "in grenze güte?", Kerbe "kerbe" "in grenze güte?", Allpass "allpass" "in grenze güte?",
    Kamm "kamm" "in grenze güte?", Equalizer "equalizer" "in grenze güte? pegel?",
    // Verformen
    Sättigen "sättigen" "in form", Verzerren "verzerren" "in antrieb", Falten "falten" "in",
    Begrenzen "begrenzen" "in", Stufen "stufen" "in anzahl", Abtastrate "abtastrate" "in frequenz",
    // Raum und Dynamik
    Hall "hall" "in größe?", Echo "echo" "in n? abstand? rückgabe? f?", Chor "chor" "in", Phaser "phaser" "in",
    Pan "pan" "in lage", Breite "breite" "in", Kompressor "kompressor" "in",
    // Aufnahmen
    Abspielen "abspielen" "aufnahme ab? tempo?", Scheiben "scheiben" "in n", Fenster "fenster" "verlauf",
    // Brücken
    Spielen "spielen" "in stimme? stimmen?", TonhöheErkennen "tonhöhe_erkennen" "in",
    EinsätzeErkennen "einsätze_erkennen" "in", Spektrum "spektrum" "in",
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
                let pid = BuiltinParam::from_label(t).unwrap_or_else(|| panic!("Eingang `{t}` fehlt für {id:?}"));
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
        "mal" => BuiltinId::Mul,
        "durch" => BuiltinId::Div,
        "neg" | "+" | "-" | "*" | "/" | "==" | "!=" | "<" | ">" | "<=" | ">=" => return None,
        _ => return BuiltinId::ALL.iter().copied().find(|b| b.name() == name),
    })
}

pub fn all_names() -> impl Iterator<Item = &'static str> {
    BuiltinId::ALL
        .iter()
        .map(|b| b.name())
        .filter(|n| n.chars().next().is_some_and(char::is_alphabetic))
        .chain(["plus", "minus", "mal", "durch"])
}

impl BuiltinId {
    /// Infix-Operator: Zeichen und Bindungsstärke (höher bindet stärker).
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
        assert_eq!(lookup("tiefpass"), Some(BuiltinId::Tiefpass));
        assert_eq!(lookup("tiefpas"), None);
    }
}
