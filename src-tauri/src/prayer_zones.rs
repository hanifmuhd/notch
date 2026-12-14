//! JAKIM prayer zones (code, places), from e-solat.gov.my (spike S2, docs/spikes/jakim-zones.md).

pub const ZONES: &[(&str, &str)] = &[
    ("JHR01", "Pulau Aur dan Pulau Pemanggil"),
    ("JHR02", "Johor Bahru, Kota Tinggi, Mersing, Kulai"),
    ("JHR03", "Kluang, Pontian"),
    ("JHR04", "Batu Pahat, Muar, Segamat, Gemas Johor, Tangkak"),
    ("KDH01", "Kota Setar, Kubang Pasu, Pokok Sena (Daerah Kecil)"),
    ("KDH02", "Kuala Muda, Yan, Pendang"),
    ("KDH03", "Padang Terap, Sik"),
    ("KDH04", "Baling"),
    ("KDH05", "Bandar Baharu, Kulim"),
    ("KDH06", "Langkawi"),
    ("KDH07", "Puncak Gunung Jerai"),
    ("KTN01", "Bachok, Kota Bharu, Machang, Pasir Mas, Pasir Puteh, Tanah Merah, Tumpat, Kuala Krai, Mukim Chiku"),
    ("KTN02", "Gua Musang (Daerah Galas Dan Bertam), Jeli, Jajahan Kecil Lojing"),
    ("MLK01", "SELURUH NEGERI MELAKA"),
    ("NGS01", "Tampin, Jempol"),
    ("NGS02", "Jelebu, Kuala Pilah, Rembau"),
    ("NGS03", "Port Dickson, Seremban"),
    ("PHG01", "Pulau Tioman"),
    ("PHG02", "Kuantan, Pekan, Muadzam Shah"),
    ("PHG03", "Jerantut, Temerloh, Maran, Bera, Chenor, Jengka"),
    ("PHG04", "Bentong, Lipis, Raub"),
    ("PHG05", "Genting Sempah, Janda Baik, Bukit Tinggi"),
    ("PHG06", "Cameron Highlands, Genting Higlands, Bukit Fraser"),
    ("PHG07", "Daerah Rompin, (Mukim Rompin, Mukim Endau, Mukim Pontian)"),
    ("PLS01", "Kangar, Padang Besar, Arau"),
    ("PNG01", "Seluruh Negeri Pulau Pinang"),
    ("PRK01", "Tapah, Slim River, Tanjung Malim"),
    ("PRK02", "Kuala Kangsar, Sg. Siput , Ipoh, Batu Gajah, Kampar"),
    ("PRK03", "Lenggong, Pengkalan Hulu, Grik"),
    ("PRK04", "Temengor, Belum"),
    ("PRK05", "Kg Gajah, Teluk Intan, Bagan Datuk, Seri Iskandar, Beruas, Parit, Lumut, Sitiawan, Pulau Pangkor"),
    ("PRK06", "Selama, Taiping, Bagan Serai, Parit Buntar"),
    ("PRK07", "Bukit Larut"),
    ("SBH01", "Bahagian Sandakan (Timur), Bukit Garam, Semawang, Temanggong, Tambisan, Bandar Sandakan, Sukau"),
    ("SBH02", "Beluran, Telupid, Pinangah, Terusan, Kuamut, Bahagian Sandakan (Barat)"),
    ("SBH03", "Lahad Datu, Silabukan, Kunak, Sahabat, Semporna, Tungku, Bahagian Tawau  (Timur)"),
    ("SBH04", "Bandar Tawau, Balong, Merotai, Kalabakan, Bahagian Tawau (Barat)"),
    ("SBH05", "Kudat, Kota Marudu, Pitas, Pulau Banggi, Bahagian Kudat"),
    ("SBH06", "Gunung Kinabalu"),
    ("SBH07", "Kota Kinabalu, Ranau, Kota Belud, Tuaran, Penampang, Papar, Putatan, Bahagian Pantai Barat"),
    ("SBH08", "Pensiangan, Keningau, Tambunan, Nabawan, Bahagian Pendalaman (Atas)"),
    ("SBH09", "Beaufort, Kuala Penyu, Sipitang, Tenom, Long Pasia, Membakut, Weston, Bahagian Pendalaman (Bawah)"),
    ("SGR01", "Gombak, Petaling, Sepang, Hulu Langat, Hulu Selangor, S.Alam"),
    ("SGR02", "Kuala Selangor, Sabak Bernam"),
    ("SGR03", "Klang, Kuala Langat"),
    // Selangor's districts from 2027 (Jabatan Mufti Negeri Selangor); times are bundled, see prayer.rs.
    ("SGRD01", "Hulu Selangor"),
    ("SGRD02", "Gombak"),
    ("SGRD03", "Petaling"),
    ("SGRD04", "Hulu Langat"),
    ("SGRD05", "Sepang"),
    ("SGRD06", "Sabak Bernam"),
    ("SGRD07", "Kuala Selangor"),
    ("SGRD08", "Klang"),
    ("SGRD09", "Kuala Langat"),
    ("SWK01", "Limbang, Lawas, Sundar, Trusan"),
    ("SWK02", "Miri, Niah, Bekenu, Sibuti, Marudi"),
    ("SWK03", "Pandan, Belaga, Suai, Tatau, Sebauh, Bintulu"),
    ("SWK04", "Sibu, Mukah, Dalat, Song, Igan, Oya, Balingian, Kanowit, Kapit"),
    ("SWK05", "Sarikei, Matu, Julau, Rajang, Daro, Bintangor, Belawai"),
    ("SWK06", "Lubok Antu, Sri Aman, Roban, Debak, Kabong, Lingga, Engkelili, Betong, Spaoh, Pusa, Saratok"),
    ("SWK07", "Serian, Simunjan, Samarahan, Sebuyau, Meludam"),
    ("SWK08", "Kuching, Bau, Lundu, Sematan"),
    ("SWK09", "Zon Khas (Kampung Patarikan)"),
    ("TRG01", "Kuala Terengganu, Marang, Kuala Nerus"),
    ("TRG02", "Besut, Setiu"),
    ("TRG03", "Hulu Terengganu"),
    ("TRG04", "Dungun, Kemaman"),
    ("WLY01", "Kuala Lumpur, Putrajaya"),
    ("WLY02", "Labuan"),
];

/// The JAKIM zone a Selangor district belonged to, for months the bundled data does not cover.
pub fn old_zone(zone: &str) -> Option<&'static str> {
    match zone {
        "SGRD01" | "SGRD02" | "SGRD03" | "SGRD04" | "SGRD05" => Some("SGR01"),
        "SGRD06" | "SGRD07" => Some("SGR02"),
        "SGRD08" | "SGRD09" => Some("SGR03"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::ZONES;

    #[test]
    fn districts_map_to_their_old_zone() {
        use super::old_zone;
        assert_eq!(old_zone("SGRD01"), Some("SGR01"));
        assert_eq!(old_zone("SGRD05"), Some("SGR01"));
        assert_eq!(old_zone("SGRD06"), Some("SGR02"));
        assert_eq!(old_zone("SGRD07"), Some("SGR02"));
        assert_eq!(old_zone("SGRD08"), Some("SGR03"));
        assert_eq!(old_zone("SGRD09"), Some("SGR03"));
        assert_eq!(old_zone("WLY01"), None);
        assert_eq!(old_zone("SGR01"), None);
    }

    #[test]
    fn nine_districts_listed_after_sgr03() {
        let i = ZONES.iter().position(|(c, _)| *c == "SGR03").unwrap();
        let names: Vec<_> = ZONES[i + 1..i + 10].iter().map(|z| *z).collect();
        assert_eq!(names, [("SGRD01", "Hulu Selangor"), ("SGRD02", "Gombak"), ("SGRD03", "Petaling"),
            ("SGRD04", "Hulu Langat"), ("SGRD05", "Sepang"), ("SGRD06", "Sabak Bernam"),
            ("SGRD07", "Kuala Selangor"), ("SGRD08", "Klang"), ("SGRD09", "Kuala Langat")]);
    }

    #[test]
    fn zones_include_wly01() {
        let kl = ZONES.iter().find(|(c, _)| *c == "WLY01").expect("WLY01");
        assert!(kl.1.contains("Kuala Lumpur"));
        let mut codes: Vec<_> = ZONES.iter().map(|(c, _)| *c).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), ZONES.len());
        assert!(ZONES.len() >= 50);
    }
}
