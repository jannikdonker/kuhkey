use zxcvbn::zxcvbn;

pub fn password_strength(password: &str, words: &[&str]) -> u8 {
    let result = zxcvbn(password, words);
    result.score() as u8
}

pub fn strength_text(points: u8) -> String {
    match points {
        4 => "Very strong".to_string(),
        3 => "Strong".to_string(),
        2 => "Okay".to_string(),
        _ => "Weak".to_string(),
    }
}
