//! Which apps answer to what is typed.

use crate::Entry;

/// Letters as one types them in a hurry: without marks, and all the i's one,
/// whatever the keyboard made of them.
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| {
            Some(match c {
                // The dot that is left of İ.
                '\u{307}' => return None,
                'ı' | 'í' | 'ì' | 'î' | 'ï' => 'i',
                'ş' | 'ś' | 'š' => 's',
                'ç' | 'ć' | 'č' => 'c',
                'ğ' => 'g',
                'ö' | 'ó' | 'ò' | 'ô' | 'õ' => 'o',
                'ü' | 'ú' | 'ù' | 'û' => 'u',
                'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'ñ' => 'n',
                c => c,
            })
        })
        .collect()
}

/// How far from the words an app is: less is nearer, None is not at all. Each
/// word has to be somewhere.
pub fn rank(entry: &Entry, words: &[&str]) -> Option<u32> {
    let name = fold(&entry.name);
    let others: Vec<String> = entry.words.iter().map(|w| fold(w)).collect();
    let program = fold(entry.program());
    let begins = |text: &str, word: &str| text.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(word));
    words.iter().try_fold(0, |sum, word| {
        let far = match () {
            _ if name == *word => 0,
            _ if name.starts_with(word) => 1,
            _ if begins(&name, word) => 2,
            _ if others.iter().any(|w| begins(w, word)) || program.starts_with(word) => 3,
            _ if name.contains(word) => 4,
            _ => return None,
        };
        Some(sum + far)
    })
}
