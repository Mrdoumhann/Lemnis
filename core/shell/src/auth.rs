//! Whether a password is right. The system decides, as it does at login: PAM,
//! by the rules in /etc/pam.d/lemnis, or those for logging in.

use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    path::Path,
    ptr,
};

/// Of PAM, but for what is the same everywhere.
const SUCCESS: c_int = 0;
const NO_MEMORY: c_int = 5;
const NO_ANSWER: c_int = 19;
const HIDDEN: c_int = 1;
const ERROR: c_int = 3;
const INFO: c_int = 4;
const LONGEST: usize = 512;

/// What was typed; nothing of it stays in memory.
pub struct Secret(Vec<u8>);

impl Default for Secret {
    fn default() -> Self {
        // It never grows, or what it grew out of would be left behind.
        Self(Vec::with_capacity(LONGEST + 1))
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.clear();
    }
}

impl Secret {
    pub fn push(&mut self, c: char) {
        let mut bytes = [0; 4];
        let text = c.encode_utf8(&mut bytes).as_bytes();
        if c != '\0' && self.0.len() + text.len() <= LONGEST {
            self.0.extend_from_slice(text);
        }
    }

    pub fn pop(&mut self) {
        // Back to where the last letter begins.
        while let Some(last) = self.0.last_mut() {
            let begins = *last & 0xc0 != 0x80;
            // Safety: it is a byte of ours; written so, it is not left out.
            unsafe { ptr::write_volatile(last, 0) };
            self.0.pop();
            if begins {
                break;
            }
        }
    }

    pub fn clear(&mut self) {
        for byte in &mut self.0 {
            // Safety: as above.
            unsafe { ptr::write_volatile(byte, 0) };
        }
        self.0.clear();
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn letters(&self) -> usize {
        self.0.iter().filter(|b| **b & 0xc0 != 0x80).count()
    }
}

#[repr(C)]
struct Question {
    style: c_int,
    text: *const c_char,
}

#[repr(C)]
struct Answer {
    text: *mut c_char,
    code: c_int,
}

#[repr(C)]
struct Talk {
    ask: extern "C" fn(c_int, *const *const Question, *mut *mut Answer, *mut c_void) -> c_int,
    with: *mut c_void,
}

#[link(name = "libpam.so.0", modifiers = "+verbatim")]
unsafe extern "C" {
    fn pam_start(service: *const c_char, user: *const c_char, talk: *const Talk, pam: *mut *mut c_void) -> c_int;
    fn pam_authenticate(pam: *mut c_void, flags: c_int) -> c_int;
    fn pam_end(pam: *mut c_void, status: c_int) -> c_int;
}

struct Said {
    password: CString,
    about: String,
}

/// PAM asks; the password is the answer to what is not to be seen.
extern "C" fn ask(count: c_int, questions: *const *const Question, answers: *mut *mut Answer, with: *mut c_void) -> c_int {
    if count <= 0 || questions.is_null() || answers.is_null() || with.is_null() {
        return NO_ANSWER;
    }
    let count = count as usize;
    // Safety: PAM gives so many questions, takes as many answers made with
    // malloc, which it frees, and hands back the `Said` it was started with,
    // which nobody else looks at meanwhile.
    unsafe {
        let said = &mut *with.cast::<Said>();
        let all = libc::calloc(count, size_of::<Answer>()).cast::<Answer>();
        if all.is_null() {
            return NO_MEMORY;
        }
        for i in 0..count {
            let question = &**questions.add(i);
            match question.style {
                HIDDEN => (*all.add(i)).text = libc::strdup(said.password.as_ptr()),
                ERROR | INFO if !question.text.is_null() => {
                    said.about = CStr::from_ptr(question.text).to_string_lossy().trim().into();
                }
                _ => {}
            }
        }
        *answers = all;
    }
    SUCCESS
}

/// The rules there are. Without any, PAM refuses all, and a lock would not open.
pub fn rules() -> Option<&'static CStr> {
    [c"lemnis", c"login"].into_iter().find(|name| {
        let name = name.to_str().unwrap_or_default();
        ["/etc/pam.d", "/usr/lib/pam.d"].iter().any(|folder| Path::new(folder).join(name).exists())
    })
}

pub fn user() -> Option<CString> {
    // Safety: it only says who runs this.
    name_of(unsafe { libc::getuid() })
}

pub fn name_of(uid: u32) -> Option<CString> {
    let mut texts: Vec<c_char> = vec![0; 16 << 10];
    // Safety: the texts found are put in `texts`, and copied while it is there.
    unsafe {
        let mut entry: libc::passwd = std::mem::zeroed();
        let mut found = ptr::null_mut();
        libc::getpwuid_r(uid, &mut entry, texts.as_mut_ptr(), texts.len(), &mut found);
        (!found.is_null()).then(|| CStr::from_ptr(entry.pw_name).to_owned())
    }
}

/// It takes a while, two seconds if it is wrong. With what PAM had to say.
pub fn is_right(mut secret: Secret) -> Result<(), String> {
    let (Some(rules), Some(user)) = (rules(), user()) else { return Err("Nobody to ask".into()) };
    let password = CString::new(std::mem::take(&mut secret.0)).unwrap_or_default();
    let mut said = Said { password, about: String::new() };
    let talk = Talk { ask, with: (&raw mut said).cast() };
    let mut pam = ptr::null_mut();
    // Safety: all that is given is there until `pam_end`.
    let right = unsafe {
        let started = pam_start(rules.as_ptr(), user.as_ptr(), &talk, &mut pam);
        if started == SUCCESS && !pam.is_null() {
            let status = pam_authenticate(pam, 0);
            pam_end(pam, status);
            status == SUCCESS
        } else {
            false
        }
    };
    let mut bytes = std::mem::take(&mut said.password).into_bytes();
    for byte in &mut bytes {
        // Safety: as for a `Secret`.
        unsafe { ptr::write_volatile(byte, 0) };
    }
    match right {
        true => Ok(()),
        false if said.about.is_empty() => Err("That is not the password".into()),
        false => Err(said.about),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_and_taken_back() {
        let mut secret = Secret::default();
        "aş夜".chars().for_each(|c| secret.push(c));
        assert_eq!(secret.letters(), 3);
        secret.pop();
        secret.pop();
        assert_eq!(secret.0, b"a");
        secret.pop();
        secret.pop();
        assert_eq!(secret.letters(), 0);
        let place = secret.0.as_ptr();
        (0..2000).for_each(|_| secret.push('ş'));
        assert!(secret.0.len() <= LONGEST && secret.0.as_ptr() == place);
    }
}
