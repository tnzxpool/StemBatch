//! Validation for user-entered text, preserving international writing systems.
#[derive(Debug, PartialEq, Eq)]
pub enum TextError {
    TooLong,
    ForbiddenCharacter,
}

pub fn validate_text(value: &str, max_chars: usize, multiline: bool) -> Result<(), TextError> {
    if value.chars().count() > max_chars || value.len() > max_chars.saturating_mul(4) {
        return Err(TextError::TooLong);
    }
    for ch in value.chars() {
        let cp = ch as u32;
        let allowed_multiline = multiline && matches!(ch, '\r' | '\n' | '\t');
        let noncharacter = (cp & 0xffff) >= 0xfffe || (0xfdd0..=0xfdef).contains(&cp);
        let hidden = (0x202a..=0x202e).contains(&cp)
            || (0x2066..=0x2069).contains(&cp)
            || matches!(cp, 0x200b | 0xfeff);
        if (ch.is_control() && !allowed_multiline)
            || matches!(cp, 0x2028 | 0x2029)
            || noncharacter
            || hidden
        {
            return Err(TextError::ForbiddenCharacter);
        }
    }
    Ok(())
}
