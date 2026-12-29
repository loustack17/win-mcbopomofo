//! The localized texts, with `%s` and `%d` standing for what is filled in.

#[derive(Clone, Debug, Default)]
pub struct Messages {
    pub cursor_between_syllables: String,
    pub syllables_required: String,
    pub syllables_maximum: String,
    pub phrase_already_exists: String,
    pub press_enter_to_add: String,
    pub marking_unavailable: String,
    pub font_annotation: String,
    /// Shown when private use characters annotate the text.
    pub font_annotation_advanced: String,
    pub boost: String,
    pub exclude: String,
    pub cancel: String,
    pub boost_prompt: String,
    pub exclude_prompt: String,
}

/// `%%` stands for `%`. A placeholder without an argument is left out.
pub fn fill(template: &str, arguments: &[&str]) -> String {
    let mut arguments = arguments.iter();
    let mut filled = String::new();
    let mut characters = template.chars();
    while let Some(character) = characters.next() {
        if character != '%' {
            filled.push(character);
            continue;
        }
        match characters.next() {
            Some('s' | 'd') => filled.push_str(arguments.next().copied().unwrap_or_default()),
            Some('%') => filled.push('%'),
            other => {
                filled.push('%');
                filled.extend(other);
            }
        }
    }
    filled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_are_filled_in_order() {
        assert_eq!(
            fill("游標在 %s 與 %s 之間", &["ㄋ", "ㄏ"]),
            "游標在 ㄋ 與 ㄏ 之間"
        );
        assert_eq!(fill("Maximum %d syllables", &["8"]), "Maximum 8 syllables");
        assert_eq!(fill("100%% %s%x %", &[]), "100% %x %");
    }
}
