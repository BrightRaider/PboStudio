//! The memory and the age of the BIOS (ADR-0018): memory that runs below what it is made for costs more performance than a few counts
//! of the curve give, and a BIOS update often changes what a core holds, so both are worth a look before Auto. Read from the tables the firmware hands to Windows (SMBIOS), without a tool and
//! without rights. What cannot be read is not judged.

/// What the firmware says about the machine.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Platform {
    /// The speed the memory runs at, in MT/s.
    pub memory_now: Option<u32>,
    /// The speed the modules are made for.
    pub memory_rated: Option<u32>,
    /// The day the BIOS was released: year, month, day.
    pub bios_date: Option<(i32, u32, u32)>,
}

impl Platform {
    /// The memory runs well below what it is made for: its profile (EXPO, XMP) is off.
    pub fn memory_below_rating(&self) -> bool {
        matches!((self.memory_now, self.memory_rated), (Some(now), Some(rated)) if now + 200 < rated)
    }

    /// The BIOS is older than a year on the day given.
    pub fn bios_is_old(&self, year: i32, month: u32) -> bool {
        self.bios_date
            .is_some_and(|(y, m, _)| (year * 12 + month as i32) - (y * 12 + m as i32) > 12)
    }
}

/// Reads this machine.
pub fn read() -> Platform {
    pbo_os::smbios().map_or_else(Platform::default, |t| parse(&t))
}

/// The structures of an SMBIOS table: each has its type, its length, its fields, and after them its texts, ended by two zeros.
fn parse(table: &[u8]) -> Platform {
    let mut p = Platform::default();
    let mut at = 0;
    while at + 4 <= table.len() {
        let (kind, length) = (table[at], table[at + 1] as usize);
        if length < 4 || at + length > table.len() {
            break;
        }
        let fields = &table[at..at + length];
        let mut end = at + length;
        while end + 1 < table.len() && (table[end] != 0 || table[end + 1] != 0) {
            end += 1;
        }
        let texts = &table[at + length..end.min(table.len())];
        let word = |offset: usize| -> Option<u32> {
            let b = fields.get(offset..offset + 2)?;
            let n = u32::from(u16::from_le_bytes([b[0], b[1]]));
            // 0 is "not known", and 0xFFFF that the number stands elsewhere.
            (n != 0 && n != 0xFFFF).then_some(n)
        };
        match kind {
            0 => {
                let number = fields.get(0x08).copied().unwrap_or(0) as usize;
                p.bios_date = number
                    .checked_sub(1)
                    .and_then(|i| texts.split(|b| *b == 0).nth(i))
                    .and_then(|t| date(&String::from_utf8_lossy(t)));
            }
            17 => {
                p.memory_rated = p.memory_rated.max(word(0x15));
                p.memory_now = p.memory_now.max(word(0x20));
            }
            127 => break,
            _ => {}
        }
        at = end + 2;
    }
    p
}

/// `mm/dd/yyyy`, as the standard wants it.
fn date(text: &str) -> Option<(i32, u32, u32)> {
    let mut parts = text.trim().split('/');
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    let year: i32 = parts.next()?.parse().ok()?;
    let fits = (1..=12).contains(&month) && (1..=31).contains(&day) && (1990..2200).contains(&year);
    fits.then_some((year, month, day))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn structure(kind: u8, length: usize, set: &[(usize, u16)], texts: &[&str]) -> Vec<u8> {
        let mut s = vec![0u8; length];
        (s[0], s[1]) = (kind, length as u8);
        for (offset, value) in set {
            s[*offset..*offset + 2].copy_from_slice(&value.to_le_bytes());
        }
        for t in texts {
            s.extend_from_slice(t.as_bytes());
            s.push(0);
        }
        if texts.is_empty() {
            s.push(0);
        }
        s.push(0);
        s
    }

    fn table() -> Vec<u8> {
        let mut t = structure(0, 0x18, &[(0x08, 3)], &["Maker", "1.S3", "08/21/2024"]);
        t.extend(structure(
            17,
            0x28,
            &[(0x15, 3600), (0x20, 2133)],
            &["DIMM A"],
        ));
        t.extend(structure(17, 0x28, &[], &[]));
        t.extend(structure(127, 4, &[], &[]));
        t
    }

    #[test]
    fn memory_and_bios_are_found_among_the_structures() {
        let p = parse(&table());
        assert_eq!((p.memory_now, p.memory_rated), (Some(2133), Some(3600)));
        assert_eq!(p.bios_date, Some((2024, 8, 21)));
        assert!(p.memory_below_rating());
        assert!(p.bios_is_old(2026, 12) && !p.bios_is_old(2025, 8));
    }

    #[test]
    fn what_cannot_be_read_is_not_judged_and_a_cut_table_is_no_accident() {
        assert!(!Platform::default().memory_below_rating());
        assert!(!Platform::default().bios_is_old(2026, 12));
        let t = table();
        for n in 0..t.len() {
            let _ = parse(&t[..n]);
        }
        assert_eq!(date("21.08.2024"), None);
    }

    #[test]
    fn this_machine_has_a_table() {
        let p = read();
        println!("{p:?}");
    }
}
