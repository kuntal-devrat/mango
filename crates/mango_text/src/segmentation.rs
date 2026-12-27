//! UAX #24 (Unicode Standard Annex #24) Unicode Script Run Segmentation.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnicodeScript {
    Latin,
    Devanagari,
    Bengali,
    Gurmukhi,
    Gujarati,
    Oriya,
    Tamil,
    Telugu,
    Kannada,
    Malayalam,
    Sinhala,
    Arabic,
    Hebrew,
    Thai,
    Lao,
    Armenian,
    Georgian,
    Cjk,
    Common,
    Inherited,
    Other,
}

impl UnicodeScript {
    /// Returns true if the script requires OpenType shaping (HarfBuzz).
    #[inline]
    pub fn is_complex(&self) -> bool {
        matches!(
            self,
            UnicodeScript::Devanagari
                | UnicodeScript::Bengali
                | UnicodeScript::Gurmukhi
                | UnicodeScript::Gujarati
                | UnicodeScript::Oriya
                | UnicodeScript::Tamil
                | UnicodeScript::Telugu
                | UnicodeScript::Kannada
                | UnicodeScript::Malayalam
                | UnicodeScript::Sinhala
                | UnicodeScript::Arabic
                | UnicodeScript::Thai
                | UnicodeScript::Lao
        )
    }
}

/// Classifies a character into a `UnicodeScript` using Servo's `unicode-script` crate (UAX #24).
pub fn char_unicode_script(ch: char) -> UnicodeScript {
    use unicode_script::{Script, UnicodeScript as _};
    match ch.script() {
        Script::Latin => UnicodeScript::Latin,
        Script::Devanagari => UnicodeScript::Devanagari,
        Script::Bengali => UnicodeScript::Bengali,
        Script::Gurmukhi => UnicodeScript::Gurmukhi,
        Script::Gujarati => UnicodeScript::Gujarati,
        Script::Oriya => UnicodeScript::Oriya,
        Script::Tamil => UnicodeScript::Tamil,
        Script::Telugu => UnicodeScript::Telugu,
        Script::Kannada => UnicodeScript::Kannada,
        Script::Malayalam => UnicodeScript::Malayalam,
        Script::Sinhala => UnicodeScript::Sinhala,
        Script::Arabic => UnicodeScript::Arabic,
        Script::Hebrew => UnicodeScript::Hebrew,
        Script::Thai => UnicodeScript::Thai,
        Script::Lao => UnicodeScript::Lao,
        Script::Armenian => UnicodeScript::Armenian,
        Script::Georgian => UnicodeScript::Georgian,
        Script::Han | Script::Hiragana | Script::Katakana | Script::Hangul => UnicodeScript::Cjk,
        Script::Common => UnicodeScript::Common,
        Script::Inherited => UnicodeScript::Inherited,
        _ => UnicodeScript::Other,
    }
}

/// A contiguous slice of text belonging to a single Unicode script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptRun<'a> {
    pub text: &'a str,
    pub script: UnicodeScript,
    pub representative_char: char,
}

/// Segments text into contiguous script runs according to UAX #24.
/// Common and Inherited characters adopt the active script of the run.
pub fn segment_script_runs<'a>(text: &'a str) -> Vec<ScriptRun<'a>> {
    if text.is_empty() {
        return Vec::new();
    }

    let mut runs = Vec::new();
    let mut current_start = 0;
    let mut current_script = UnicodeScript::Common;
    let mut representative_ch = ' ';

    for (idx, ch) in text.char_indices() {
        let ch_script = char_unicode_script(ch);

        if ch_script == UnicodeScript::Common || ch_script == UnicodeScript::Inherited {
            // Inherit active script
            continue;
        }

        if current_script == UnicodeScript::Common {
            // First typed script encountered in the string or run
            current_script = ch_script;
            representative_ch = ch;
        } else if ch_script != current_script {
            // Script boundary reached: emit preceding run
            if idx > current_start {
                runs.push(ScriptRun {
                    text: &text[current_start..idx],
                    script: current_script,
                    representative_char: representative_ch,
                });
            }
            current_start = idx;
            current_script = ch_script;
            representative_ch = ch;
        }
    }

    if current_start < text.len() {
        let final_script = if current_script == UnicodeScript::Common {
            UnicodeScript::Latin
        } else {
            current_script
        };
        let rep = if representative_ch == ' ' {
            text[current_start..].chars().next().unwrap_or(' ')
        } else {
            representative_ch
        };
        runs.push(ScriptRun {
            text: &text[current_start..],
            script: final_script,
            representative_char: rep,
        });
    }

    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_segment_google_multilingual_offered_in() {
        let text = "Google offered in: हिन्दी বাংলা తెలుగు मराठी தமிழ் ગુજરાતી ಕನ್ನಡ മലയാളം ਪੰਜਾਬੀ";
        let runs = segment_script_runs(text);
        assert!(!runs.is_empty());

        let scripts: Vec<UnicodeScript> = runs.iter().map(|r| r.script).collect();
        assert_eq!(scripts[0], UnicodeScript::Latin);
        assert!(scripts.contains(&UnicodeScript::Devanagari));
        assert!(scripts.contains(&UnicodeScript::Bengali));
        assert!(scripts.contains(&UnicodeScript::Telugu));
        assert!(scripts.contains(&UnicodeScript::Tamil));
        assert!(scripts.contains(&UnicodeScript::Gujarati));
        assert!(scripts.contains(&UnicodeScript::Kannada));
        assert!(scripts.contains(&UnicodeScript::Malayalam));
        assert!(scripts.contains(&UnicodeScript::Gurmukhi));
    }

    #[test]
    fn test_segment_pure_latin_and_pure_indic() {
        let latin_runs = segment_script_runs("Hello World 123!");
        assert_eq!(latin_runs.len(), 1);
        assert_eq!(latin_runs[0].script, UnicodeScript::Latin);

        let hindi_runs = segment_script_runs("नमस्ते दुनिया");
        assert_eq!(hindi_runs.len(), 1);
        assert_eq!(hindi_runs[0].script, UnicodeScript::Devanagari);
    }
}
