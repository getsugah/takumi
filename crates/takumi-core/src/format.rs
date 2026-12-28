//! Présentation des valeurs en français (utilisée par l'interface et l'outil en ligne de commande).

/// « 1 h 05 min », « 12 min 04 s », « 45 s ».
pub fn duree(secondes: f64) -> String {
    if !secondes.is_finite() || secondes < 0.0 {
        return "—".into();
    }
    let s = secondes.round() as u64;
    let (h, m, s) = (s / 3600, (s % 3600) / 60, s % 60);
    match (h, m) {
        (0, 0) => format!("{s} s"),
        (0, _) => format!("{m} min {s:02} s"),
        _ => format!("{h} h {m:02} min"),
    }
}

/// Ancienneté d'une information : « à l'instant », « il y a 42 s », « il y a 3 min ».
pub fn anciennete(secondes: f64) -> String {
    if !secondes.is_finite() || secondes < 0.0 {
        return "date inconnue".into();
    }
    let s = secondes.round() as u64;
    match s {
        0..=4 => "à l'instant".into(),
        5..=59 => format!("il y a {s} s"),
        60..=3599 => format!("il y a {} min", s / 60),
        _ => format!("il y a {} h {:02} min", s / 3600, (s % 3600) / 60),
    }
}

/// « 21,6 °C » (virgule décimale française).
pub fn temperature(t: f64) -> String {
    format!("{t:.1} °C").replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durees() {
        assert_eq!(duree(45.0), "45 s");
        assert_eq!(duree(724.0), "12 min 04 s");
        assert_eq!(duree(3900.0), "1 h 05 min");
        assert_eq!(duree(-1.0), "—");
    }

    #[test]
    fn anciennetes() {
        assert_eq!(anciennete(2.0), "à l'instant");
        assert_eq!(anciennete(42.0), "il y a 42 s");
        assert_eq!(anciennete(185.0), "il y a 3 min");
        assert_eq!(temperature(21.58), "21,6 °C");
    }
}
