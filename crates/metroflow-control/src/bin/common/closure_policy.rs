//! Prespecified settings of the existing routing law, shared by launcher and verifier.
//! Hurdles change predicted absolute gain only. The relative gain stays at 15%.
pub fn settings(name: &str) -> Result<(&'static str, String), String> {
    let (args, update, absolute, enroute) = match name {
        "standard" => ("", 60, 60, "on"),
        "departure" => (";enroute=off", 60, 60, "off"),
        "fast" => (";route_update=10", 10, 60, "on"),
        "fast-departure" => (";route_update=10;enroute=off", 10, 60, "off"),
        "gain300" => (";route_update=10;route_abs=300", 10, 300, "on"),
        "gain900" => (";route_update=10;route_abs=900", 10, 900, "on"),
        "gain1800" => (";route_update=10;route_abs=1800", 10, 1800, "on"),
        _ => return Err(format!("unknown policy variant {name}")),
    };
    Ok((args, format!(";routing=dynamic;route_update={update};route_rel=0.15;route_abs={absolute};route_max=2;route_gap=300;enroute={enroute}")))
}

#[cfg(test)]
mod tests {
    use super::settings;
    #[test]
    fn strict_policy_and_independent_receipt_form() {
        assert!(settings("gain0").is_err());
        assert_eq!(settings("gain900").unwrap(), (";route_update=10;route_abs=900", ";routing=dynamic;route_update=10;route_rel=0.15;route_abs=900;route_max=2;route_gap=300;enroute=on".into()));
        assert_eq!(settings("standard").unwrap().0, "");
        assert!(settings("fast-departure")
            .unwrap()
            .1
            .ends_with("enroute=off"));
    }
}
