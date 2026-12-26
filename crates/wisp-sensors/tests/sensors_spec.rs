use wisp_core::model::{CpuTempProviderPref, CpuTempSource};
use wisp_sensors::HardwareMonitor;
use wisp_sensors::cpu_temp::{StaticAcpiDetector, parse_hwinfo_sm2_cpu_temp};
use wisp_sensors::gpu::{
    aggregate_pdh_gpu_engine_usage, is_virtual_display_adapter, parse_pdh_gpu_luid_and_engine,
};

/// Constructs a synthetic HWiNFO SM2 binary buffer matching the exact packed layout.
fn build_fake_hwinfo_sm2(readings: &[(&str, &str, f64)]) -> Vec<u8> {
    const HEADER_SIZE: u32 = 44;
    const READING_SIZE: u32 = 312;

    let mut buf = Vec::new();
    buf.extend_from_slice(&0x5369_5748_u32.to_le_bytes()); // magic 'SiWH'
    buf.extend_from_slice(&1_u32.to_le_bytes()); // version
    buf.extend_from_slice(&1_u32.to_le_bytes()); // version2
    buf.extend_from_slice(&1_766_700_000_i64.to_le_bytes()); // last_update
    buf.extend_from_slice(&HEADER_SIZE.to_le_bytes()); // offset_of_sensor_section
    buf.extend_from_slice(&0_u32.to_le_bytes()); // size_of_sensor_element
    buf.extend_from_slice(&0_u32.to_le_bytes()); // num_sensor_elements
    buf.extend_from_slice(&HEADER_SIZE.to_le_bytes()); // offset_of_reading_section
    buf.extend_from_slice(&READING_SIZE.to_le_bytes()); // size_of_reading_element
    buf.extend_from_slice(&(readings.len() as u32).to_le_bytes()); // num_reading_elements
    assert_eq!(buf.len(), HEADER_SIZE as usize);

    for (idx, (label, unit, val)) in readings.iter().enumerate() {
        let mut elem = vec![0_u8; READING_SIZE as usize];
        // type = 1 (SENSOR_TYPE_TEMP)
        elem[0..4].copy_from_slice(&1_u32.to_le_bytes());
        // sensor_index = 0
        elem[4..8].copy_from_slice(&0_u32.to_le_bytes());
        // reading_id
        elem[8..12].copy_from_slice(&(idx as u32).to_le_bytes());
        // label_orig [12..140]
        let lb = label.as_bytes();
        elem[12..12 + lb.len().min(127)].copy_from_slice(&lb[..lb.len().min(127)]);
        // label_user [140..268]
        elem[140..140 + lb.len().min(127)].copy_from_slice(&lb[..lb.len().min(127)]);
        // unit [268..284]
        let ub = unit.as_bytes();
        elem[268..268 + ub.len().min(15)].copy_from_slice(&ub[..ub.len().min(15)]);
        // value f64 [284..292]
        elem[284..292].copy_from_slice(&val.to_le_bytes());
        buf.extend_from_slice(&elem);
    }

    buf
}

#[test]
fn hwinfo_sm2_parser_selects_cpu_package_and_rejects_bad_magic() {
    let raw = build_fake_hwinfo_sm2(&[
        ("Motherboard", "C", 34.0),
        ("Core Max", "C", 61.5),
        ("CPU Package", "C", 58.2),
        ("GPU Temperature", "C", 49.0),
    ]);
    let parsed = parse_hwinfo_sm2_cpu_temp(&raw).expect("should find CPU Package");
    assert!((parsed - 58.2).abs() < 0.01);

    let mut bad = raw.clone();
    bad[0] = 0x00;
    assert_eq!(parse_hwinfo_sm2_cpu_temp(&bad), None);
    assert_eq!(parse_hwinfo_sm2_cpu_temp(&[1, 2, 3]), None);
}

#[test]
fn static_acpi_detector_distinguishes_frozen_placeholder_from_live_sensor() {
    let mut detector = StaticAcpiDetector::new();
    // Constant 27.85 C across 4 samples separated by 1s -> StaticAcpi
    assert_eq!(detector.observe(27.85, 0), CpuTempSource::OfficialAcpi);
    assert_eq!(detector.observe(27.85, 1_000), CpuTempSource::OfficialAcpi);
    assert_eq!(detector.observe(27.85, 2_000), CpuTempSource::OfficialAcpi);
    assert_eq!(detector.observe(27.85, 4_000), CpuTempSource::StaticAcpi);

    // Varying reading -> back to OfficialAcpi
    assert_eq!(detector.observe(46.2, 5_000), CpuTempSource::OfficialAcpi);
}

#[test]
fn pdh_gpu_engine_parser_extracts_luid_and_aggregates_per_engine() {
    let instance = "pid_9940_luid_0x00000000_0x00012A4C_phys_0_eng_0_engtype_3D";
    let (luid, eng) = parse_pdh_gpu_luid_and_engine(instance).unwrap();
    assert_eq!(luid, (0x0000_0000, 0x0001_2A4C));
    assert_eq!(eng, "3D");

    let samples = [
        (
            "pid_100_luid_0x00000000_0x00012A4C_phys_0_eng_0_engtype_3D",
            14.5_f64,
        ),
        (
            "pid_200_luid_0x00000000_0x00012A4C_phys_0_eng_0_engtype_3D",
            22.0_f64,
        ),
        (
            "pid_300_luid_0x00000000_0x00012A4C_phys_0_eng_1_engtype_Copy",
            9.0_f64,
        ),
    ];
    let map = aggregate_pdh_gpu_engine_usage(samples.iter().copied());
    // 3D total = 36.5, Copy total = 9.0 -> max engine = 36.5%
    let usage = map.get(&(0, 0x0001_2A4C)).copied().unwrap();
    assert!((usage - 36.5).abs() < 0.01);
}

#[test]
fn virtual_adapter_classifier_identifies_software_and_virtual_displays() {
    assert!(is_virtual_display_adapter(
        "Microsoft Basic Render Driver",
        0x1414,
        0,
        true
    ));
    assert!(is_virtual_display_adapter(
        "GameViewer Virtual Display Adapter",
        0,
        0,
        false
    ));
    assert!(!is_virtual_display_adapter(
        "NVIDIA GeForce RTX 5060",
        0x10DE,
        8 * 1024 * 1024 * 1024,
        false
    ));
}

#[test]
fn live_hardware_monitor_samples_windows_cpu_and_gpu() {
    let mut monitor = HardwareMonitor::new();
    let _first = monitor.sample(CpuTempProviderPref::Auto, None);
    std::thread::sleep(std::time::Duration::from_millis(300));
    let snap = monitor.sample(CpuTempProviderPref::Auto, None);

    assert!(!snap.cpu.name.is_empty());
    assert!(snap.cpu.logical_processors > 0);
    assert!((0.0..=100.0).contains(&snap.cpu.usage_percent));
    assert!(snap.timestamp_ms > 0);

    // On machines with a hardware GPU (like this workstation), active_gpu should be present.
    eprintln!("LIVE SNAPSHOT: {snap:#?}");
    if let Some(gpu) = snap.active_gpu() {
        assert!(!gpu.name.is_empty());
    }
}
