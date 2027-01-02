//! Décodage et encodage des trames Bluetooth (FTMS et cardio). Aucune E/S ici.
use uuid::Uuid;

pub const fn u16id(n: u16) -> Uuid {
    Uuid::from_u128(0x0000_0000_0000_1000_8000_0080_5f9b_34fb | ((n as u128) << 96))
}
pub const SVC_FTMS: Uuid = u16id(0x1826);
pub const SVC_HR: Uuid = u16id(0x180D);
pub const SVC_POWER: Uuid = u16id(0x1818);
pub const C_BIKE_DATA: Uuid = u16id(0x2AD2);
pub const C_POWER_RANGE: Uuid = u16id(0x2AD8);
pub const C_CONTROL: Uuid = u16id(0x2AD9);
pub const C_STATUS: Uuid = u16id(0x2ADA);
pub const C_HR: Uuid = u16id(0x2A37);
pub const C_POWER: Uuid = u16id(0x2A63);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    /// Rien à piloter (hors séance).
    Idle,
    Erg(i16),
    /// Pente 0 %.
    Free,
}

pub const REQUEST_CONTROL: [u8; 1] = [0x00];
pub const START: [u8; 1] = [0x07];

impl Target {
    pub fn encode(self) -> Vec<u8> {
        match self {
            Target::Erg(w) => {
                let b = w.to_le_bytes();
                vec![0x05, b[0], b[1]]
            }
            // vent 0, pente 0, Crr 0.004, Cw 0.51
            Target::Idle | Target::Free => vec![0x11, 0, 0, 0, 0, 40, 51],
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BikeData {
    pub speed: Option<f32>,
    pub cadence: Option<f32>,
    pub power: Option<f32>,
    pub hr: Option<f32>,
}

impl BikeData {
    pub fn text(&self) -> String {
        [
            self.power.map(|x| format!("{x:.0} W")),
            self.hr.map(|x| format!("{x:.0} bpm")),
            self.cadence.map(|x| format!("{x:.0} tr/min")),
            self.speed.map(|x| format!("{x:.1} km/h").replace('.', ",")),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
    }
}

/// `1826` pour un service standard, l'identifiant entier sinon.
pub fn short(id: &Uuid) -> String {
    let n = (id.as_u128() >> 96) as u32;
    if n <= 0xFFFF && u16id(n as u16) == *id { format!("{n:04x}") } else { id.to_string() }
}

/// Trame « Indoor Bike Data » (0x2AD2). Une trame tronquée garde ce qui a pu être lu.
pub fn bike_data(b: &[u8]) -> BikeData {
    let mut d = BikeData::default();
    let mut i = 0usize;
    let mut take = |n: usize| -> Option<u32> {
        let s = b.get(i..i + n)?;
        i += n;
        Some(s.iter().rev().fold(0u32, |a, x| (a << 8) | *x as u32))
    };
    let _ = (|| -> Option<()> {
        let f = take(2)?;
        let has = |bit: u32| f & (1 << bit) != 0;
        if !has(0) {
            d.speed = Some(take(2)? as f32 * 0.01);
        }
        if has(1) {
            take(2)?;
        }
        if has(2) {
            d.cadence = Some(take(2)? as f32 * 0.5);
        }
        if has(3) {
            take(2)?;
        }
        if has(4) {
            take(3)?;
        }
        if has(5) {
            take(2)?;
        }
        if has(6) {
            d.power = Some((take(2)? as u16 as i16).max(0) as f32);
        }
        if has(7) {
            take(2)?;
        }
        if has(8) {
            take(3)?;
            take(2)?;
        }
        if has(9) {
            d.hr = Some(take(1)? as f32).filter(|h| *h > 0.0);
        }
        Some(())
    })();
    d
}

/// Trame « Heart Rate Measurement » (0x2A37).
pub fn heart_rate(b: &[u8]) -> Option<f32> {
    let v = if b.first()? & 1 == 0 { *b.get(1)? as u16 } else { u16::from_le_bytes([*b.get(1)?, *b.get(2)?]) };
    (v > 0).then_some(v as f32)
}

/// Trame « Cycling Power Measurement » (0x2A63) : drapeaux sur 16 bits, puis watts signés.
pub fn meter_power(b: &[u8]) -> Option<f32> {
    Some(i16::from_le_bytes([*b.get(2)?, *b.get(3)?]).max(0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_court() {
        assert_eq!(SVC_FTMS.to_string(), "00001826-0000-1000-8000-00805f9b34fb");
        assert_eq!(short(&SVC_FTMS), "1826");
        let own = Uuid::from_u128(0x6E40FEC1_B5A3_F393_E0A9_E50E24DCCA9E);
        assert_eq!(short(&own), own.to_string());
    }
    #[test]
    fn erg_250w() {
        assert_eq!(Target::Erg(250).encode(), vec![0x05, 0xFA, 0x00]);
    }
    #[test]
    fn trame_velo() {
        // vitesse 30,00 km/h, cadence 90, puissance 250, FC 142
        let f: u16 = 1 << 2 | 1 << 6 | 1 << 9;
        let mut b = f.to_le_bytes().to_vec();
        b.extend(3000u16.to_le_bytes());
        b.extend(180u16.to_le_bytes());
        b.extend(250i16.to_le_bytes());
        b.push(142);
        assert_eq!(bike_data(&b), BikeData { speed: Some(30.0), cadence: Some(90.0), power: Some(250.0), hr: Some(142.0) });
        // tronquée : pas de panique, et on garde le début
        assert_eq!(bike_data(&b[..6]).cadence, Some(90.0));
        assert_eq!(bike_data(&b[..6]).power, None);
        assert_eq!(bike_data(&[]), BikeData::default());
    }
    #[test]
    fn trame_velo_champs_sautes() {
        // distance (24 bits) + résistance avant la puissance, sans vitesse
        let f: u16 = 1 | 1 << 4 | 1 << 5 | 1 << 6;
        let mut b = f.to_le_bytes().to_vec();
        b.extend([1, 2, 3, 9, 9]);
        b.extend(180i16.to_le_bytes());
        assert_eq!(bike_data(&b), BikeData { power: Some(180.0), ..Default::default() });
    }
    #[test]
    fn capteur_de_puissance() {
        assert_eq!(meter_power(&[0x20, 0, 0x2C, 0x01, 9, 9, 9, 9]), Some(300.0));
        assert_eq!(meter_power(&[0, 0, 0xFF, 0xFF]), Some(0.0));
        assert_eq!(meter_power(&[0, 0, 1]), None);
    }
    #[test]
    fn cardio() {
        assert_eq!(heart_rate(&[0x00, 72]), Some(72.0));
        assert_eq!(heart_rate(&[0x01, 0x2C, 0x01]), Some(300.0));
        assert_eq!(heart_rate(&[0x10, 150, 0, 1]), Some(150.0));
        assert_eq!(heart_rate(&[0x00, 0]), None);
        assert_eq!(heart_rate(&[]), None);
    }
}
