// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Canonical compile-time data table of all 204 selectable instruments, maker models,
//! pickup wirings, pianos, organs, strings, winds, brass, percussion, and vocal archetypes.

use super::solvers::{PianoModelPreset, VocalRegisterStyle};
use super::{InstrumentBookPrior, InstrumentFamily, PhysicalDispersionLaw, ProvenanceTier};

const HARMONIC_1_TO_8: &[f64] = &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
const CLARINET_ODD_MODES: &[f64] = &[1.0, 3.0, 5.0, 7.0, 9.0, 11.0];
const RHODES_CANTILEVER_MODES: &[f64] = &[1.0, 6.2669, 17.5475];
const MARIMBA_ARCH_MODES: &[f64] = &[1.0, 4.0, 10.0];
const XYLOPHONE_QUINT_MODES: &[f64] = &[1.0, 3.0, 6.0];
const FREE_BAR_GLOCK_MODES: &[f64] = &[1.0, 2.7565, 5.4039, 8.933];
const TUBULAR_CHIME_MODES: &[f64] = &[0.5, 1.0, 1.4938, 2.0864, 2.80];
const TIMPANI_AIR_LOADED_MODES: &[f64] = &[1.0, 1.50, 2.00, 2.50, 3.00];
const TABLA_SYAHI_MODES: &[f64] = &[1.0, 2.0, 3.0, 4.0, 5.0];
const STEELPAN_FACET_MODES: &[f64] = &[1.0, 2.0, 3.0, 4.0];
const HEMONY_CARILLON_MODES: &[f64] = &[0.5, 1.0, 1.2, 1.5, 2.0, 2.5];
const HAMMOND_DRAWBAR_MODES: &[f64] = &[0.5, 1.0, 1.4983, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0];

macro_rules! prior {
    (
        $id:literal, $name:literal, $fam:ident, $disp:ident $( ( $($disp_arg:expr),* $(,)? ) )?, $prov:ident, $cit:literal,
        ($fmin:expr, $fmax:expr), $modes:expr, $ratios:ident, $cut:expr, $qb:expr, $bloom:expr,
        ($df:expr, $ds:expr), $tol:expr, $sum:literal
    ) => {
        InstrumentBookPrior {
            id: $id,
            display_name: $name,
            family: InstrumentFamily::$fam,
            dispersion: PhysicalDispersionLaw::$disp $( ( $($disp_arg),* ) )?,
            provenance: ProvenanceTier::$prov,
            primary_citation: $cit,
            f0_range_hz: ($fmin, $fmax),
            modal_or_formant_hz: $modes,
            overtone_ratios: $ratios,
            characteristic_cutoff_or_peak_hz: $cut,
            loaded_q_or_brassiness: $qb,
            dynamic_bloom_db_per_oct: $bloom,
            decay_fast_slow_db_per_s: ($df, $ds),
            pitch_or_tuning_tolerance_cents: $tol,
            physical_law_summary: $sum,
        }
    };
}

/// Complete single-source-of-truth catalog of 204 selectable instruments and vocal archetypes.
#[allow(clippy::large_const_arrays)]
pub const CATALOG_204: [InstrumentBookPrior; 204] = [
    prior!("steinway_model_d_274", "Steinway & Sons Model D 274 cm Concert Grand", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::SteinwayModelD274), PublishedModelEngineering, "Fletcher (1964); Rigaud et al. (2013, JASA 133:3107)", (27.5, 4186.0), &[95.0, 220.0, 1050.0, 2400.0], HARMONIC_1_TO_8, 1050.0, 0.7, 12.2, (26.5, 1.95), 1.5, "274 cm concert grand scale with 1.05 kHz soundboard rib-waveguide crossover and long singing aftersound"),
    prior!("steinway_model_b_211_uiowa", "Steinway & Sons Model B 211 cm Studio Grand (UIowa Benchmark)", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::SteinwayModelB211Uiowa), MeasuredSpecimen, "UIowa MIS 18-Take Neumann KM 84 Calibration; Weinreich (1977)", (27.5, 4186.0), &[105.0, 245.0, 1100.0, 2550.0], HARMONIC_1_TO_8, 1100.0, 0.68, 11.4, (28.1, 2.45), 1.5, "211 cm studio grand benchmark exhibiting +9.4 to +12.8 dB/oct felt bloom and Weinreich trichord double-decay"),
    prior!("steinway_model_o_180", "Steinway & Sons Model O 180 cm Living-Room Grand", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::SteinwayModelO180), PublishedModelEngineering, "Rigaud et al. (2013); Chaigne & Askenfelt (1994)", (27.5, 4186.0), &[118.0, 270.0, 1180.0], HARMONIC_1_TO_8, 1180.0, 0.65, 10.6, (30.2, 3.1), 1.8, "180 cm chamber grand with intimate midrange focus and faster prompt-to-aftersound handover"),
    prior!("steinway_model_m_170", "Steinway & Sons Model M 170 cm Medium Grand", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::SteinwayModelM170), PublishedModelEngineering, "Rigaud et al. (2013); Fletcher (1964)", (27.5, 4186.0), &[124.0, 285.0, 1220.0], HARMONIC_1_TO_8, 1220.0, 0.64, 10.2, (31.5, 3.4), 2.0, "170 cm medium grand balancing warm home-studio bass dispersion with clear mid-treble articulation"),
    prior!("steinway_k52_vertegrand_upright", "Steinway & Sons K-52 132 cm Orchestral Upright", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::SteinwayK52VertegrandUpright), PublishedModelEngineering, "Fletcher (1964); Conklin (1996, JASA 99:3286)", (27.5, 4186.0), &[132.0, 310.0, 1280.0], HARMONIC_1_TO_8, 1280.0, 0.63, 9.8, (33.0, 3.85), 2.0, "132 cm tall upright soundboard matching baby-grand speaking length with direct vertical radiation"),
    prior!("boesendorfer_290_imperial", "Boesendorfer 290 Imperial 97-Key Concert Grand", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::Boesendorfer290Imperial97Key), MeasuredSpecimen, "Boesendorfer Vienna Mensuration; Fletcher (1964)", (16.35, 4186.0), &[65.0, 185.0, 980.0, 2150.0], HARMONIC_1_TO_8, 980.0, 0.72, 11.8, (24.5, 1.75), 1.5, "290 cm eight-octave scale down to 16.35 Hz C0 coupled into resonant solid-spruce rim case"),
    prior!("boesendorfer_225_semi_concert", "Boesendorfer 225 92-Key Semi-Concert Grand", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::Boesendorfer225SemiConcert92Key), PublishedModelEngineering, "Boesendorfer Vienna Acoustic Specification", (21.83, 4186.0), &[78.0, 205.0, 1030.0, 2250.0], HARMONIC_1_TO_8, 1030.0, 0.69, 11.2, (26.8, 2.15), 1.5, "225 cm chamber-hall grand extending down to 21.83 Hz F0 for sympathetic sub-harmonic enrichment"),
    prior!("fazioli_f308_concert_grand", "Fazioli F308 308 cm Four-Pedal Concert Grand", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::FazioliF308FourPedalConcert), PublishedModelEngineering, "Fazioli Sacile Red-Spruce Specification; Shockley (2018)", (27.5, 4186.0), &[88.0, 210.0, 1020.0, 2650.0], HARMONIC_1_TO_8, 1020.0, 0.74, 12.6, (23.8, 1.7), 1.5, "308 cm extra-long concert grand with lowest bass inharmonicity and fourth-pedal reduced hammer blow"),
    prior!("yamaha_cfx_concert_grand", "Yamaha CFX 275 cm Flagship Concert Grand", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::YamahaCfxConcert275), PublishedModelEngineering, "Yamaha Kakegawa Concert Grand Specification", (27.5, 4186.0), &[98.0, 235.0, 1160.0, 2750.0], HARMONIC_1_TO_8, 1160.0, 0.71, 12.5, (27.0, 2.05), 1.5, "275 cm concert grand voiced for high orchestral projection and crisp upper-register bell clarity"),
    prior!("yamaha_c7x_studio_grand", "Yamaha C7X 227 cm Studio Recording Standard Grand", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::YamahaC7xStudio227), PublishedModelEngineering, "Yamaha C7X Acoustic Mensuration; Conklin (1996)", (27.5, 4186.0), &[108.0, 255.0, 1240.0, 2850.0], HARMONIC_1_TO_8, 1240.0, 0.7, 12.0, (28.8, 2.35), 1.5, "227 cm modern pop, jazz, and rock studio workhorse with forward 1.24-2.85 kHz attack definition"),
    prior!("yamaha_u3_studio_upright", "Yamaha U3 131 cm Professional Studio Upright", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::YamahaU3StudioUpright131), PublishedModelEngineering, "Yamaha U-Series Upright Mensuration", (27.5, 4186.0), &[136.0, 320.0, 1320.0], HARMONIC_1_TO_8, 1320.0, 0.63, 10.1, (33.5, 3.9), 2.0, "131 cm studio upright delivering tight low-mid punch and direct close-miked transient snap"),
    prior!("yamaha_b1_compact_upright", "Yamaha b1 109 cm Compact Continental Upright", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::YamahaB1CompactUpright109), PublishedModelEngineering, "Fletcher (1964) Short-Scale Copper-Wound Dispersion", (27.5, 4186.0), &[152.0, 360.0, 1390.0], HARMONIC_1_TO_8, 1390.0, 0.59, 9.0, (36.5, 4.6), 2.5, "109 cm short-scale upright with wider octave Railsback stretch and warm boxy midrange charm"),
    prior!("bluethner_model_1_aliquot", "Julius Bluethner Model 1 280 cm Aliquot 4-String Grand", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::BluethnerModel1Aliquot280), PublishedModelEngineering, "Bluethner Leipzig 1873 Aliquot Patent; Conklin (1996)", (27.5, 4186.0), &[94.0, 225.0, 1040.0, 2350.0], HARMONIC_1_TO_8, 1040.0, 0.73, 11.6, (25.5, 1.85), 1.5, "280 cm concert grand adding an unstruck fourth sympathetic Aliquot octave string from G4 upward"),
    prior!("bechstein_d282_concert_grand", "C. Bechstein D 282 cm Berlin Concert Grand", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::BechsteinD282Concert), PublishedModelEngineering, "Bechstein Seifhennersdorf Concert Specification", (27.5, 4186.0), &[92.0, 218.0, 1060.0, 2420.0], HARMONIC_1_TO_8, 1060.0, 0.7, 11.9, (25.8, 1.9), 1.5, "282 cm German concert grand prized for singing vocal cantabile midrange transparency"),
    prior!("shigeru_kawai_sk_ex", "Shigeru Kawai SK-EX 278 cm Handcrafted Concert Grand", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::ShigeruKawaiSkEx278), PublishedModelEngineering, "Kawai Ryuyo Concert Research Lab Mensuration", (27.5, 4186.0), &[95.0, 228.0, 1080.0, 2500.0], HARMONIC_1_TO_8, 1080.0, 0.71, 12.1, (25.4, 1.88), 1.5, "278 cm aged-spruce concert grand combining wide pp-to-ff dynamic span with silky treble decay"),
    prior!("pleyel_1843_chopin_grand", "Ignace Pleyel 1843 Parallel-Strung Romantic Grand", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::Pleyel1843ChopinRomantic), MeasuredSpecimen, "Musee de la Musique Historical Piano Mensuration (A4=435 Hz)", (32.3, 3100.0), &[125.0, 340.0, 1380.0], HARMONIC_1_TO_8, 1380.0, 0.54, 9.6, (38.0, 4.8), 2.5, "Parallel-strung wrought-iron and brass strings with distinct register colors and fast crystalline clarity"),
    prior!("broadwood_1817_fortepiano", "John Broadwood 1817 Six-Octave English Fortepiano", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::Broadwood1817Fortepiano), MeasuredSpecimen, "Fletcher & Rossing (1998, Ch. 12 Historical Pianos)", (32.7, 2093.0), &[140.0, 390.0, 1480.0], HARMONIC_1_TO_8, 1480.0, 0.5, 8.8, (42.0, 5.6), 3.0, "Leather-capped wooden frame triple-strung fortepiano with lively transient bark and rapid singing decay"),
    prior!("cinematic_felt_rail_spinet", "Felt-Rail Muted 98 cm Indie / Cinematic Spinet Upright", GrandAndUprightPianos, ScaleMappedPiano(PianoModelPreset::FeltRailMutedSpinetUpright), FamilyAcousticEquation, "Chaigne & Askenfelt (1994) Soft-Compliance Hammer Contact Time Law", (27.5, 4186.0), &[165.0, 385.0, 920.0], HARMONIC_1_TO_8, 920.0, 0.42, 6.2, (35.0, 4.9), 4.0, "Celeste felt strip inserted between hammers and short stiff strings for warm dark cinematic intimacy"),
    prior!("fender_rhodes_mark_i_stage_73", "Fender Rhodes Mark I Stage 73 Tine Electric Piano", ElectromechanicalAndPipeKeys, CantileverTineOrReed, MeasuredSpecimen, "Euler-Bernoulli Cantilever Theory; Bernardini et al. (2019/2026)", (41.2, 2637.0), &[261.6, 1639.6, 2400.0], RHODES_CANTILEVER_MODES, 2400.0, 0.58, 10.4, (18.0, 2.1), 2.0, "Asymmetric steel tine and tonebar 1 : 6.2669 : 17.5475 modes with quadratic magnetic-pickup 2f0 bloom"),
    prior!("fender_rhodes_suitcase_88", "Fender Rhodes Mark I Suitcase 88 Stereo Vibrato Piano", ElectromechanicalAndPipeKeys, CantileverTineOrReed, PublishedModelEngineering, "Rhodes Service Manual 88-Key Alnico Preamp Specification", (27.5, 4186.0), &[180.0, 1580.0, 2250.0], RHODES_CANTILEVER_MODES, 2250.0, 0.6, 10.8, (17.5, 2.05), 2.0, "Full 88-key tine bank through dual-lamp stereo panning preamp and warm 4x12 cabinet"),
    prior!("rhodes_mark_v_1984", "Rhodes Mark V 1984 High-Velocity Extended-Throw Tine Piano", ElectromechanicalAndPipeKeys, CantileverTineOrReed, PublishedModelEngineering, "Rhodes 1984 Optimized Cam-Throw Specification", (41.2, 2637.0), &[261.6, 1640.0, 2750.0], RHODES_CANTILEVER_MODES, 2750.0, 0.64, 12.4, (18.5, 2.15), 2.0, "Redesigned hammer cam delivering wider fortissimo second-harmonic bark and bell chime"),
    prior!("wurlitzer_200a_reed_ep", "Wurlitzer 200A Polarized Electrostatic Steel-Reed Piano", ElectromechanicalAndPipeKeys, CantileverTineOrReed, MeasuredSpecimen, "Wurlitzer US Patent 3,391,250; Fletcher & Rossing (1998)", (55.0, 2093.0), &[320.0, 1450.0, 2100.0], RHODES_CANTILEVER_MODES, 2100.0, 0.66, 11.8, (24.0, 3.8), 2.5, "Lead-soldered clamped flat steel reed inside 147 V DC comb plate transitioning from warm purr to reed bite"),
    prior!("wurlitzer_140b_tube_reed", "Wurlitzer 140B Vintage Tube-Amplified Steel-Reed Piano", ElectromechanicalAndPipeKeys, CantileverTineOrReed, PublishedModelEngineering, "Wurlitzer 1962 140B Reed Mensuration", (55.0, 2093.0), &[290.0, 1350.0, 1950.0], RHODES_CANTILEVER_MODES, 1950.0, 0.62, 11.2, (25.0, 4.1), 2.5, "Thicker vintage steel reeds and tube preamp saturation yielding woody soul and R&B midrange"),
    prior!("hohner_clavinet_d6_ab", "Hohner Clavinet D6 Tangent-Struck Dual-Pickup Keyboard", ElectromechanicalAndPipeKeys, StiffStringFletcher(0.000_65), PublishedModelEngineering, "Ernst Zacharias Hohner Clavinet D6 Schematic & String Scale", (43.65, 1760.0), &[420.0, 1350.0, 3100.0], HARMONIC_1_TO_8, 3100.0, 1.45, 11.5, (29.0, 4.5), 2.5, "Rubber-tipped tangent trapping helically wound strings against anvil across dual magnetic pickups"),
    prior!("hohner_pianet_t", "Hohner Pianet T Silicone-Pad Plucked-Reed Keyboard", ElectromechanicalAndPipeKeys, CantileverTineOrReed, PublishedModelEngineering, "Ernst Zacharias Hohner Electromagnetic Reed Specification", (65.4, 2093.0), &[280.0, 1150.0], RHODES_CANTILEVER_MODES, 1650.0, 0.45, 7.2, (22.0, 3.6), 2.5, "Silicone suction pads gently plucking magnetized reeds for soft mellow 1960s jazz-pop warmth"),
    prior!("yamaha_cp80_electric_grand", "Yamaha CP-80 88-Key Piezo-Bridge Portable Electric Grand", ElectromechanicalAndPipeKeys, ScaleMappedPiano(PianoModelPreset::YamahaCp80PiezoElectricGrand), PublishedModelEngineering, "Yamaha 1978 Individual-String Piezoelectric Bridge Specification", (27.5, 4186.0), &[160.0, 780.0, 1850.0], HARMONIC_1_TO_8, 1850.0, 0.67, 11.0, (26.0, 3.2), 2.0, "Short copper-wound grand strings driving direct bridge piezo sensors with shimmering chorus-ready clarity"),
    prior!("mustel_concert_celesta", "Auguste Mustel Five-Octave Felt-Hammer Steel-Bar Celesta", ElectromechanicalAndPipeKeys, UndercutArchBar, FamilyAcousticEquation, "Rossing (2000, Science of Percussion Instruments Free-Bar Modes)", (261.63, 4186.0), &[523.3, 1440.0, 2820.0], FREE_BAR_GLOCK_MODES, 2600.0, 0.42, 6.8, (19.0, 2.8), 2.0, "Felt piano hammers striking free-free steel plates over wooden Helmholtz box resonators"),
    prior!("taskin_1769_double_harpsichord", "Pascal Taskin 1769 French Double-Manual Harpsichord", ElectromechanicalAndPipeKeys, StiffStringFletcher(0.000_09), MeasuredSpecimen, "Di Veroli (2016); Edinburgh Russell Collection (A4=409 Hz)", (50.2, 1860.0), &[145.0, 409.0, 1650.0, 3600.0], HARMONIC_1_TO_8, 3600.0, 0.34, 3.2, (24.0, 3.9), 2.0, "Low-tension brass and iron scaling plucked by quill plectra producing shimmering 1/k upper harmonics"),
    prior!("ruckers_1638_flemish_harpsichord", "Ioannes Ruckers 1638 Antwerp Flemish Harpsichord", ElectromechanicalAndPipeKeys, StiffStringFletcher(0.000_11), MeasuredSpecimen, "Grant O'Brien (1990, Ruckers Stringing & Construction)", (55.0, 1760.0), &[165.0, 480.0, 1820.0, 3400.0], HARMONIC_1_TO_8, 3400.0, 0.36, 3.4, (26.0, 4.3), 2.0, "Short-scaled Flemish poplar case delivering punchy dark fundamental pluck and vocal polyphonic clarity"),
    prior!("italian_cypress_virginal", "17th-Century Italian Box-Cypress Plucked Virginal", ElectromechanicalAndPipeKeys, StiffStringFletcher(0.000_10), FamilyAcousticEquation, "Fletcher & Rossing (1998, Ch. 11 Plucked Keyboards)", (65.4, 1568.0), &[210.0, 620.0, 2100.0], HARMONIC_1_TO_8, 2900.0, 0.38, 3.0, (30.0, 5.1), 2.5, "Near-center plucking geometry emphasizing hollow odd harmonics on thin Mediterranean cypress"),
    prior!("silbermann_1746_clavichord", "Gottfried Silbermann Unfretted Tangent-Struck Clavichord", ElectromechanicalAndPipeKeys, StiffStringFletcher(0.000_14), FamilyAcousticEquation, "Thwaites & Fletcher (1981, JASA 69:1476 Clavichord Acoustics)", (55.0, 1568.0), &[190.0, 540.0, 1750.0], HARMONIC_1_TO_8, 1950.0, 0.4, 7.5, (34.0, 5.8), 3.5, "Brass tangent remaining in string contact during note hold enabling direct Bebung finger vibrato"),
    prior!("schnitger_1693_st_jacobi_organ", "Arp Schnitger 1693 St. Jacobi Hamburg Baroque Pipe Organ", ElectromechanicalAndPipeKeys, ConicalOrOpenHarmonic, MeasuredSpecimen, "Topfer (1833); Ahrend 1993 St. Jacobi 80 mm WS Mensuration", (16.35, 4186.0), &[125.0, 520.0, 2100.0, 4200.0], HARMONIC_1_TO_8, 4200.0, 1.681793, 2.5, (0.0, 14.0), 1.5, "4000 high-lead pipes on 80 mm water-column wind with gentle chiff transient and Topfer 1:1.6818 scaling"),
    prior!("cavaille_coll_1862_st_sulpice_organ", "Aristide Cavaille-Coll 1862 Saint-Sulpice Symphonic Organ", ElectromechanicalAndPipeKeys, ConicalOrOpenHarmonic, MeasuredSpecimen, "Saint-Sulpice 90-150 mm WS Tiered Barker-Lever Specification", (16.35, 4186.0), &[95.0, 440.0, 1850.0, 3800.0], HARMONIC_1_TO_8, 3800.0, 1.681793, 3.0, (0.0, 11.0), 1.5, "7000 pipes with pierced overblowing harmonic flutes and high-pressure reed choruses"),
    prior!("topfer_principal_8ft_diapason", "Topfer Normalmensur 8-Foot Open Principal Diapason Rank", ElectromechanicalAndPipeKeys, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Topfer (1833, Die Orgelbaukunst 2^(-s/16) Halving on 17th Pipe)", (65.41, 2093.0), &[261.6, 1046.5, 3136.0], HARMONIC_1_TO_8, 3500.0, 1.681793, 2.0, (0.0, 16.0), 1.5, "Reference 155.5 mm 8-foot C open flue rank halving diameter every sixteen semitones"),
    prior!("stopped_gedackt_8ft_flute_rank", "Stopped Oak 8-Foot Gedackt Closed-Flue Organ Rank", ElectromechanicalAndPipeKeys, CylindricalClosedOdd, FamilyAcousticEquation, "Fletcher & Rossing (1998, Ch. 17 Organ Flue Pipes)", (65.41, 2093.0), &[261.6, 784.9, 1308.1], CLARINET_ODD_MODES, 1850.0, 0.4, 1.8, (0.0, 18.0), 1.5, "Stoppered quarter-wave wooden pipe suppressing even harmonics for pure hollow flute foundation"),
    prior!("hammond_b3_tonewheel_full", "Laurens Hammond B-3 91-Tonewheel Synchronous Organ", ElectromechanicalAndPipeKeys, ConicalOrOpenHarmonic, MeasuredSpecimen, "Hammond (1934, US Patent 1,956,350); 1200 RPM Integer Gear Table", (32.7, 5919.9), &[440.0, 880.0, 1318.5, 2637.0], HAMMOND_DRAWBAR_MODES, 5900.0, 0.28, 3.5, (0.0, 45.0), 0.71, "91 steel wheels driven within -0.71..+0.20c of 12-TET plus key-click and 6.87 Hz LC scanner vibrato"),
    prior!("vox_continental_transistor_combo", "1965 Vox Continental Top-Octave-Divider Transistor Organ", ElectromechanicalAndPipeKeys, ConicalOrOpenHarmonic, PublishedModelEngineering, "Jennings Musical Industries 1965 Saw/Foundation/Reed Filter Spec", (65.41, 2093.0), &[520.0, 1480.0, 2950.0], HARMONIC_1_TO_8, 3200.0, 0.45, 2.0, (0.0, 55.0), 1.0, "Twelve master oscillators with frequency-divider square/saw drawbars for bright 1960s garage cut"),
    prior!("concert_free_reed_accordion", "Italian Cassotto Tone-Chamber Free-Reed Concert Accordion", ElectromechanicalAndPipeKeys, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Cottingham (2011, Acoustics Today Free-Reed Instruments)", (55.0, 2093.0), &[480.0, 1150.0, 2350.0], HARMONIC_1_TO_8, 2450.0, 0.54, 7.8, (0.0, 22.0), 2.5, "90-degree mahogany Cassotto chamber mellowing dual musette-detuned steel free reeds"),
    prior!("stradivari_1715_titian_violin", "Antonio Stradivari 1715 Titian Violin", BowedStrings, ConicalOrOpenHarmonic, MeasuredSpecimen, "Strad3D (Zygmuntowicz & Curtin 2009); Bissinger (2008, JASA 124:1764)", (196.0, 3520.0), &[275.0, 405.0, 475.0, 548.0, 2450.0], HARMONIC_1_TO_8, 2450.0, 0.68, 8.6, (0.0, 14.0), 2.0, "Highest Strad3D band-averaged high-frequency directional projection above 2.45 kHz bridge hill"),
    prior!("stradivari_1734_willemotte_violin", "Antonio Stradivari 1734 Willemotte Violin", BowedStrings, ConicalOrOpenHarmonic, MeasuredSpecimen, "Strad3D; Bissinger & Rowe (JVSA Modal Cohort)", (196.0, 3520.0), &[273.0, 408.0, 472.0, 538.0, 2380.0], HARMONIC_1_TO_8, 2380.0, 0.58, 8.2, (0.0, 14.0), 2.0, "Steep 17.6 mm top-plate arching delivering widest omnidirectional concert-hall radiation"),
    prior!("stradivari_1715_il_cremonese_violin", "Antonio Stradivari 1715 Il Cremonese Golden-Period Violin", BowedStrings, ConicalOrOpenHarmonic, MeasuredSpecimen, "Sacconi (1972); Applied Optics (2009, 48:C165)", (196.0, 3520.0), &[276.0, 410.0, 476.0, 542.0, 2410.0], HARMONIC_1_TO_8, 2410.0, 0.65, 8.5, (0.0, 14.0), 2.0, "Reference 16 mm Cremonese arch balancing strong A0 radiativity with centered 2.41 kHz bridge hill"),
    prior!("stradivari_1716_messiah_violin", "Antonio Stradivari 1716 Messiah Reference Violin", BowedStrings, ConicalOrOpenHarmonic, MeasuredSpecimen, "Ashmolean Museum Mensuration; Grissino-Mayer et al. (2004)", (196.0, 3520.0), &[277.0, 478.0, 545.0, 2430.0], HARMONIC_1_TO_8, 2430.0, 0.66, 8.4, (0.0, 14.0), 2.0, "Pristine unworn G-mould Stradivari graduation preserving full top-plate stiffness"),
    prior!("stradivari_1708_davidoff_tua_violin", "Antonio Stradivari 1708 Davidoff & Tua Twin-Mould Violin", BowedStrings, ConicalOrOpenHarmonic, MeasuredSpecimen, "Le Conte, Le Moyne & Ollivier (2012, HAL-00811010)", (196.0, 3520.0), &[257.0, 462.0, 532.0, 2400.0], HARMONIC_1_TO_8, 2400.0, 0.61, 8.3, (0.0, 14.0), 2.0, "Same-year identical-mould Paris museum pair superposed tightly at 257 Hz Helmholtz air mode"),
    prior!("guarneri_1735_plowden_violin", "Giuseppe Guarneri del Gesu 1735 Plowden Violin", BowedStrings, ConicalOrOpenHarmonic, MeasuredSpecimen, "Strad3D; Bissinger (2008); Nia et al. (2015, Proc. R. Soc. A)", (196.0, 3520.0), &[278.0, 383.0, 468.0, 511.0, 2320.0], HARMONIC_1_TO_8, 2320.0, 0.64, 9.0, (0.0, 13.5), 2.0, "Low 14.1 mm arch, minimum 511 Hz B1+ wood mode, 383 Hz corpus shear, and honeyed A0/A1 power"),
    prior!("guarneri_1743_il_cannone_violin", "Giuseppe Guarneri del Gesu 1743 Il Cannone (ex-Paganini)", BowedStrings, ConicalOrOpenHarmonic, MeasuredSpecimen, "Genoa Palazzo Tursi Conservation & Modal Study", (196.0, 3520.0), &[280.0, 485.0, 560.0, 2520.0], HARMONIC_1_TO_8, 2520.0, 0.72, 9.4, (0.0, 13.0), 2.0, "Thickly graduated late Guarneri plates supporting heavy bow force without wolf collapse"),
    prior!("amati_1666_grand_pattern_violin", "Nicolo Amati Grand-Pattern Cremonese Chamber Violin", BowedStrings, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Nia et al. (2015) Early Cremonese F-Hole Conductance Benchmark", (196.0, 3322.0), &[270.0, 458.0, 528.0, 2240.0], HARMONIC_1_TO_8, 2240.0, 0.52, 7.4, (0.0, 15.0), 2.0, "High-scooped Amati arching and shorter f-hole perimeter producing sweet intimate chamber silk"),
    prior!("baroque_gut_strung_violin", "Baroque Unwrapped Sheep-Gut Violin (A4=415 Hz)", BowedStrings, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Woodhouse (2014, Rep. Prog. Phys. 77:115901 Bowed-String Physics)", (185.0, 2960.0), &[268.0, 460.0, 530.0, 2150.0], HARMONIC_1_TO_8, 2150.0, 0.48, 7.0, (0.0, 16.5), 2.5, "Lower string tension and lighter bass-bar producing fast bow-articulation chiff and warm upper roll-off"),
    prior!("hardanger_sympathetic_fiddle", "Norwegian Hardanger Fiddle (4 Bowed + 5 Sympathetic Strings)", BowedStrings, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Buen (2006, Hardanger Fiddle Bridge & Sympathetic Resonance)", (220.0, 3136.0), &[295.0, 520.0, 1450.0, 2650.0], HARMONIC_1_TO_8, 2650.0, 0.67, 8.8, (0.0, 9.5), 2.5, "Flat bridge encouraging double-stops while five under-strings add shimmering sympathetic halo"),
    prior!("stradivari_1690_medici_tenor_viola", "Cremonese 41.5 cm Concert Alto-Tenor Viola", BowedStrings, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Fletcher & Rossing (1998, Ch. 10 Viola Modal Scaling); Meyer (2009)", (130.81, 2093.0), &[225.0, 375.0, 430.0, 1820.0], HARMONIC_1_TO_8, 1820.0, 0.58, 8.1, (0.0, 14.0), 2.5, "225 Hz A0 air cavity and 1.82 kHz bridge hill imparting dark vocal alto-register nasal warmth"),
    prior!("gasparo_da_salo_brescian_viola", "Gasparo da Salo Deep-Rib Brescian Solo Viola", BowedStrings, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Meyer (2009); Rossing (2010, Science of String Instruments)", (130.81, 2093.0), &[212.0, 355.0, 412.0, 1680.0], HARMONIC_1_TO_8, 1680.0, 0.6, 8.3, (0.0, 13.5), 2.5, "Large Brescian body volume lowering A0 to 212 Hz for cello-like C-string depth"),
    prior!("montagnana_cremonese_concert_cello", "Domenico Montagnana CT-Benchmarked Wide-Bout Concert Cello", BowedStrings, ConicalOrOpenHarmonic, MeasuredSpecimen, "Sirr & Waddle (1997, Radiology 203:801); McLennan (UNSW)", (65.41, 1318.5), &[98.0, 178.0, 214.0, 1020.0, 1450.0], HARMONIC_1_TO_8, 1450.0, 0.63, 8.8, (0.0, 11.5), 2.5, "Wide Venetian bouts yielding powerful 98 Hz A0 chest foundation and dual 1.0-1.45 kHz bridge hills"),
    prior!("stradivari_1711_duport_forma_b_cello", "Antonio Stradivari Forma B Solo Projection Concert Cello", BowedStrings, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Bissinger (2010); McLennan UNSW Cello Bridge Admittance", (65.41, 1318.5), &[104.0, 186.0, 224.0, 1120.0, 1580.0], HARMONIC_1_TO_8, 1580.0, 0.67, 9.1, (0.0, 11.5), 2.5, "Compact Forma B Stradivari geometry focusing tenor A-string projection across large orchestras"),
    prior!("goffriller_venetian_dark_cello", "Matteo Goffriller Deep-Rib Venetian Chamber Cello", BowedStrings, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Rossing (2010, Ch. 12 Cello Cavity & Plate Modes)", (65.41, 1318.5), &[94.0, 172.0, 206.0, 1360.0], HARMONIC_1_TO_8, 1360.0, 0.59, 8.5, (0.0, 11.0), 2.5, "94 Hz low Helmholtz cavity tuning enriching C2 and G2 fundamentals without baritone nasal glare"),
    prior!("baroque_five_string_piccolo_cello", "Baroque Five-String Violoncello Piccolo (C2-E4 Tuning)", BowedStrings, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Rossing (2010) Historical Bowed Violoncello Scaling", (65.41, 1568.0), &[114.0, 205.0, 248.0, 1650.0], HARMONIC_1_TO_8, 1650.0, 0.57, 8.0, (0.0, 12.5), 2.5, "Smaller body and added E4 gut top string crafted for high Bach cantata and suite obligatos"),
    prior!("orchestral_3_4_flatback_double_bass", "Orchestral 3/4 Flat-Back Four-String Double Bass", BowedStrings, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Askenfelt (1986); Meyer (2009, Orchestral Contrabass Formants)", (41.2, 392.0), &[62.0, 98.0, 126.0, 780.0], HARMONIC_1_TO_8, 780.0, 0.55, 7.8, (0.0, 10.5), 3.0, "62 Hz A0 cavity resonance and 780 Hz bridge hill anchoring symphonic low end"),
    prior!("five_string_low_c_symphonic_bass", "Symphonic 4/4 Carved-Back Five-String Bass to C1", BowedStrings, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Meyer (2009); Fletcher & Rossing (1998, Contrabass Modes)", (32.7, 392.0), &[56.0, 92.0, 118.0, 720.0], HARMONIC_1_TO_8, 720.0, 0.57, 8.0, (0.0, 9.8), 3.0, "Full 4/4 arched-back corpus sustaining 32.7 Hz sub-contra C1 fundamentals"),
    prior!("jazz_pizzicato_gut_upright_bass", "Jazz Pizzicato Gut-Core Upright Bass", BowedStrings, StiffStringFletcher(0.000_35), FamilyAcousticEquation, "Askenfelt (1986) Plucked Contrabass Finger-Release Spectrum", (41.2, 349.2), &[64.0, 102.0, 680.0], HARMONIC_1_TO_8, 680.0, 0.48, 7.2, (16.5, 3.8), 3.5, "High-action gut-core strings plucked sideways by full finger pad for woody walking-bass thump"),
    prior!("seven_string_bass_viola_da_gamba", "French Seven-String Fretted Bass Viola da Gamba", BowedStrings, ConicalOrOpenHarmonic, FamilyAcousticEquation, "viol-measuring Corpus; Rossing (2010, Ch. 11 Viols)", (55.0, 1046.5), &[112.0, 210.0, 1280.0], HARMONIC_1_TO_8, 1280.0, 0.51, 7.5, (0.0, 13.0), 2.5, "Thin flat soundpost-adjusted plates, gut frets, and C-holes yielding clear chordal consort resonance"),
    prior!("chinese_python_skin_erhu", "Suzhou Rosewood & Python-Skin Two-String Erhu", BowedStrings, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Rossing (2010, Ch. 16 Asian Bowed Lutes)", (293.66, 2349.3), &[520.0, 960.0, 1480.0, 2850.0], HARMONIC_1_TO_8, 1480.0, 0.66, 9.2, (0.0, 15.0), 3.5, "Hexagonal drum covered in tensioned python skin radiating vocalic 960-1480 Hz membrane formants"),
    prior!("indian_35_sympathetic_sarangi", "Hindustani Cedar Sarangi (3 Bowed Gut + 35 Taraf Strings)", BowedStrings, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Rossing (2010) Goat-Parchment Bridge Bowed Chordophones", (130.81, 1568.0), &[240.0, 680.0, 1620.0, 2700.0], HARMONIC_1_TO_8, 1620.0, 0.69, 9.0, (0.0, 8.5), 3.5, "Cuticle-stopped heavy gut strings on parchment belly surrounded by thirty-five chromatic taraf resonators"),
    prior!("torres_1888_se114_classical", "Antonio de Torres 1888 SE 114 Classical Guitar (ex-Tarrega)", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_08), MeasuredSpecimen, "Romanillos (1987); Gore & Gilet (2011)", (82.41, 1046.5), &[98.0, 182.0, 230.0, 960.0], HARMONIC_1_TO_8, 1850.0, 0.44, 8.4, (15.5, 3.4), 3.0, "650 mm scale seven-fan-braced Spanish spruce top setting the modern classical guitar triplet standard"),
    prior!("hauser_1937_segovia_classical", "Hermann Hauser I 1937 Concert Classical Guitar (ex-Segovia)", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_08), MeasuredSpecimen, "Metropolitan Museum Technical Drawing; French (2009)", (82.41, 1046.5), &[100.0, 185.0, 234.0, 980.0], HARMONIC_1_TO_8, 1920.0, 0.46, 8.6, (15.2, 3.3), 3.0, "2.65 mm Italian spruce top and 84 mm soundhole balancing focused polyphonic balance with singing treble"),
    prior!("ramirez_1a_1960s_cedar_classical", "Jose Ramirez III 1960s 1A Red-Cedar 664 mm Classical Guitar", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_09), MeasuredSpecimen, "Sound & Vibration (2026) 0.05 Hz Laser Ramírez Benchmark", (82.41, 1046.5), &[94.0, 176.0, 224.0, 940.0], HARMONIC_1_TO_8, 1820.0, 0.48, 8.9, (14.8, 3.2), 3.0, "Long 664 mm scale and low-density Western red cedar top delivering immediate dark romantic volume"),
    prior!("smallman_lattice_carbon_classical", "Greg Smallman Balsa-Carbon Lattice-Braced Concert Classical", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_08), PublishedModelEngineering, "Gore & Gilet (2011, Lattice Soundboard Mass-Stiffness Ratio)", (82.41, 1046.5), &[92.0, 168.0, 218.0, 1120.0], HARMONIC_1_TO_8, 2050.0, 0.53, 9.4, (16.8, 3.8), 3.0, "Featherweight carbon-balsa lattice top with heavy arched back maximizing radiation efficiency"),
    prior!("spanish_cypress_flamenco_blanca", "Conde Hermanos Spanish Cypress Flamenca Blanca Guitar", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_09), FamilyAcousticEquation, "Gore & Gilet (2011, Flamenco Low-Box Triplet Tuning)", (82.41, 987.77), &[106.0, 198.0, 246.0, 1180.0], HARMONIC_1_TO_8, 2150.0, 0.51, 9.8, (19.5, 4.9), 3.5, "Shallow Mediterranean cypress body producing explosive rasgueado attack and fast dry chord separation"),
    prior!("martin_d28_rosewood_dreadnought", "C. F. Martin D-28 Rosewood/Spruce Dreadnought", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_18), MeasuredSpecimen, "Rossing, Popp & Polstein (1985); Gore & Gilet (2011)", (82.41, 1174.7), &[102.0, 180.0, 193.0, 227.0, 2150.0], HARMONIC_1_TO_8, 2150.0, 0.54, 9.6, (13.8, 2.75), 3.0, "102 Hz free air cavity coupled to 193 Hz X-braced spruce top and East Indian rosewood active back"),
    prior!("martin_d18_mahogany_dreadnought", "C. F. Martin D-18 Scalloped-Braced Mahogany Dreadnought", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_18), PublishedModelEngineering, "French (2009); Gore & Gilet (2011) Mahogany Back Damping", (82.41, 1174.7), &[104.0, 184.0, 232.0, 2080.0], HARMONIC_1_TO_8, 2080.0, 0.52, 9.4, (14.5, 2.95), 3.0, "Lighter mahogany back and forward-shifted scalloped X-bracing emphasizing woody fundamental bluegrass punch"),
    prior!("martin_00028_auditorium_fingerstyle", "C. F. Martin 000-28 24.9-Inch Auditorium Fingerstyle Guitar", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_17), PublishedModelEngineering, "Gore & Gilet (2011) Small-Body Fingerstyle Modal Balance", (82.41, 1174.7), &[112.0, 196.0, 242.0, 2220.0], HARMONIC_1_TO_8, 2220.0, 0.5, 9.2, (14.9, 3.1), 3.0, "24.9 in short scale and shallower auditorium waist preventing 100 Hz boom under close studio microphones"),
    prior!("gibson_j45_round_shoulder_mahogany", "Gibson J-45 24.75-Inch Round-Shoulder Mahogany Dreadnought", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_19), PublishedModelEngineering, "French (2009) Short-Scale Round-Shoulder Dreadnought", (82.41, 1174.7), &[105.0, 188.0, 236.0, 1980.0], HARMONIC_1_TO_8, 1980.0, 0.49, 9.0, (15.6, 3.45), 3.0, "24.75 in scale and mahogany body delivering dry midrange vocal accompaniment thump without strident ring"),
    prior!("gibson_sj200_maple_jumbo", "Gibson SJ-200 17-Inch Flame-Maple Super Jumbo Acoustic", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_18), PublishedModelEngineering, "Rossing (2010) Jumbo Guitar Cavity Scaling", (82.41, 1174.7), &[88.0, 168.0, 215.0, 2320.0], HARMONIC_1_TO_8, 2320.0, 0.55, 9.8, (13.5, 2.85), 3.0, "Huge 17 in lower bout dropping A0 to 88 Hz while reflective maple back keeps rhythm strumming crisp"),
    prior!("taylor_814ce_v_class_auditorium", "Taylor 814ce V-Class Braced Grand Auditorium Acoustic", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_17), PublishedModelEngineering, "Powers V-Class Longitudinal-Rocking Mode Bracing Patent", (82.41, 1318.5), &[108.0, 192.0, 240.0, 2450.0], HARMONIC_1_TO_8, 2450.0, 0.56, 9.7, (13.2, 2.6), 2.0, "Symmetric V-bracing separating stiffness and rocking modes to reduce wolf beats and extend sustain"),
    prior!("guild_f512_rosewood_twelve_string", "Guild F-512 Jumbo Rosewood Twelve-String Acoustic Guitar", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_19), PublishedModelEngineering, "Fletcher & Rossing (1998) Paired-Course Octave Beating", (82.41, 1318.5), &[92.0, 174.0, 222.0, 2550.0], HARMONIC_1_TO_8, 2550.0, 0.6, 10.4, (14.0, 2.8), 3.5, "Four octave-paired wound courses plus two unison treble courses generating natural harpsichord shimmer"),
    prior!("selmer_maccaferri_oval_hole_gypsy", "Selmer-Maccaferri Petit-Bouche 670 mm Gypsy Jazz Guitar", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_15), PublishedModelEngineering, "uhasselt/IRCAM Selmer-Maccaferri Pliage Soundboard Study", (82.41, 1318.5), &[118.0, 215.0, 680.0, 1950.0], HARMONIC_1_TO_8, 1950.0, 0.57, 10.2, (18.5, 4.4), 3.0, "Long 670 mm scale, heat-bent pliage spruce arch, and small oval hole projecting barking single-note leads"),
    prior!("national_style_o_brass_resonator", "National Style O Spun-Aluminum Cone Brass Resonator Guitar", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_22), FamilyAcousticEquation, "Rossing (2010, Ch. 3.9 Resonator Cone Guitars)", (73.42, 1174.7), &[145.0, 520.0, 1280.0, 2750.0], HARMONIC_1_TO_8, 2750.0, 0.68, 10.8, (17.0, 3.5), 3.5, "9.5 in spun-aluminum biscuit cone inside nickel-plated brass body radiating metallic blues honk"),
    prior!("gibson_l5_17inch_carved_archtop", "Gibson L-5 17-Inch Carved-Spruce F-Hole Acoustic Archtop", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_21), FamilyAcousticEquation, "Rossing (2010, Ch. 3.8 F-Hole Archtop Guitar Modes)", (82.41, 1174.7), &[122.0, 235.0, 540.0, 1750.0], HARMONIC_1_TO_8, 1750.0, 0.53, 8.8, (18.0, 4.2), 3.0, "Violin-carved spruce top with parallel tone bars and f-holes cutting cleanly through big-band brass"),
    prior!("gibson_f5_loar_1923_mandolin", "Gibson 1923 Lloyd Loar F-5 Carved Master Mandolin", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_28), MeasuredSpecimen, "Cohen & Rossing (2003, JASA 114:2312 F-5 Mandolin Modes)", (196.0, 2637.0), &[305.0, 545.0, 1650.0, 2950.0], HARMONIC_1_TO_8, 2950.0, 0.62, 10.0, (22.0, 4.8), 2.5, "Tap-tuned carved spruce/maple double-course mandolin with 305 Hz f-hole A0 and bluegrass chop bark"),
    prior!("neapolitan_bowlback_mandolin", "Vinaccia Neapolitan Ribbed-Bowl Spruce Mandolin", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_25), FamilyAcousticEquation, "Rossing (2010, Ch. 5 Mandolin Family Acoustics)", (196.0, 2637.0), &[285.0, 510.0, 1850.0, 3100.0], HARMONIC_1_TO_8, 3100.0, 0.58, 9.5, (24.0, 5.2), 2.5, "Canted thin spruce table over deep fluted rosewood bowl optimized for classical tremolo sustain"),
    prior!("gibson_mastertone_5string_banjo", "Mastertone 11-Inch Cast-Bronze Tone-Ring Five-String Banjo", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_16), MeasuredSpecimen, "Dickey (2003); Stephey & Moore (2008, JASA 124:3276 Banjo)", (146.83, 1568.0), &[225.0, 410.0, 980.0, 2650.0], HARMONIC_1_TO_8, 2650.0, 0.72, 11.2, (26.0, 5.9), 3.0, "High-tension 11 in Mylar membrane over 20-hole bronze tone ring trading sustain for instant transient snap"),
    prior!("openback_clawhammer_frailing_banjo", "Open-Back 12-Inch Calfskin-Head Clawhammer Banjo", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_15), FamilyAcousticEquation, "Politzer (2014, Open-Back Banjo Physics Caltech Preprint)", (130.81, 1174.7), &[185.0, 360.0, 820.0, 1750.0], HARMONIC_1_TO_8, 1750.0, 0.5, 8.6, (24.0, 5.4), 3.5, "12 in natural skin head without rear reflector yielding plunky Old-Time hollow membrane warmth"),
    prior!("kamaka_koaloha_soprano_ukulele", "Hawaiian Koa Re-Entrant Soprano Ukulele", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_07), FamilyAcousticEquation, "Rossing (2010) Small Plucked Lute Helmholtz Scaling", (261.63, 1568.0), &[265.0, 465.0, 1450.0], HARMONIC_1_TO_8, 1850.0, 0.45, 7.6, (21.0, 4.9), 3.5, "345 mm scale solid koa body with high G4 re-entrant fourth string and 265 Hz cavity bounce"),
    prior!("concert_tenor_low_g_ukulele", "Hawaiian Koa Linear Low-G Tenor Ukulele", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_08), FamilyAcousticEquation, "Rossing (2010) Plucked Lute Cavity Scaling", (196.0, 1568.0), &[215.0, 395.0, 1520.0], HARMONIC_1_TO_8, 1920.0, 0.47, 8.0, (19.0, 4.4), 3.0, "432 mm tenor scale extending down to wound G3 for classical guitar-like solo sustain"),
    prior!("lyon_healy_style23_concert_pedal_harp", "Lyon & Healy Style 23 47-String Concert Grand Pedal Harp", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_12), MeasuredSpecimen, "Firth (1977); Waltham & Kotlicki (2008, JASA 124:1774 Harp)", (32.7, 3136.0), &[145.0, 340.0, 1150.0, 2250.0], HARMONIC_1_TO_8, 2250.0, 0.56, 9.2, (12.5, 2.3), 2.0, "Tapered Sitka spruce soundboard driven directly at 35 deg string angle across wire, gut, and nylon registers"),
    prior!("celtic_34string_lever_harp", "Celtic 34-String Fluorocarbon & Gut Folk Lever Harp", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_11), FamilyAcousticEquation, "Waltham (2010, Lever Harp Soundbox Modes)", (65.41, 2093.0), &[175.0, 410.0, 1320.0], HARMONIC_1_TO_8, 2100.0, 0.52, 8.6, (14.0, 2.7), 2.5, "Lower string tension than pedal harp producing bell-like midrange bloom and light wooden resonance"),
    prior!("renaissance_8course_pearwood_lute", "16th-Century Eight-Course Double-Strung Gut Renaissance Lute", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_06), FamilyAcousticEquation, "Fletcher & Rossing (1998, Ch. 9 Lutes)", (73.42, 987.77), &[135.0, 290.0, 1180.0], HARMONIC_1_TO_8, 1680.0, 0.41, 7.4, (18.5, 4.3), 3.5, "1.5 mm thin carved-rose spruce belly over pearwood bowl radiating delicate paired-course gut overtones"),
    prior!("ravi_shankar_jawari_concert_sitar", "Calcutta Concert Sitar (Parabolic Jawari Bridge + 13 Taraf)", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_20), MeasuredSpecimen, "Raman (1921); Vyasarayani, Birkett & McPhee (2009, JASA 125:EL272)", (98.0, 1174.7), &[190.0, 740.0, 1850.0, 3600.0], HARMONIC_1_TO_8, 3600.0, 0.75, 11.8, (13.0, 2.4), 3.5, "Curved deer-horn jawari bridge periodically wrapping string termination to generate shimmering energy cascade"),
    prior!("arabic_11string_fretless_oud", "Damascus Walnut & Spruce Eleven-String Fretless Oud", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_07), FamilyAcousticEquation, "Rossing (2010, Ch. 6 Middle Eastern Lutes)", (65.41, 783.99), &[105.0, 215.0, 880.0], HARMONIC_1_TO_8, 1550.0, 0.46, 8.2, (17.5, 4.1), 3.5, "Three-soundhole unvarnished spruce face over deep staved bowl yielding woody microtonal maqam depth"),
    prior!("japanese_13string_paulownia_koto", "Paulownia-Hollowed Thirteen-String Japanese Koto", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_09), MeasuredSpecimen, "Ando (1986, J. Acoust. Soc. Jpn. Koto Body Modes)", (110.0, 1174.7), &[160.0, 420.0, 1250.0], HARMONIC_1_TO_8, 1950.0, 0.51, 8.8, (15.0, 3.2), 3.0, "182 cm hollowed kiri-wood beam with movable ivory/resin ji bridges and expressive left-hand pitch bends"),
    prior!("chinese_21string_concert_guzheng", "Twenty-One-String Paulownia Concert Guzheng", AcousticAndWorldPluckedStrings, StiffStringFletcher(0.000_11), FamilyAcousticEquation, "Rossing (2010, Ch. 15 East Asian Zithers)", (73.42, 1174.7), &[135.0, 380.0, 1420.0, 2650.0], HARMONIC_1_TO_8, 2650.0, 0.57, 9.6, (13.8, 2.85), 3.0, "Nylon-wrapped steel strings over curved paulownia soundboard producing cascading pentatonic harp resonance"),
    prior!("fender_strat_vintage_neck_alnico5", "Vintage Fender Stratocaster Alnico V Neck Pickup", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_14), MeasuredSpecimen, "Zollner (Ch. 5.1); Lemme (2013); Tillman (2002)", (82.41, 1396.9), &[165.0, 330.0, 660.0, 3200.0], HARMONIC_1_TO_8, 3200.0, 1.6, 8.5, (11.5, 1.9), 2.5, "25.5 in scale L/4 neck node nulling fourth harmonic (330 Hz open E2) with L=2.4 H glassy 3.2 kHz bell peak"),
    prior!("fender_strat_vintage_middle_alnico5", "Vintage Fender Stratocaster Alnico V Middle Pickup", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_14), MeasuredSpecimen, "Zollner (Ch. 5.1); Tillman (2002)", (82.41, 1396.9), &[271.0, 542.0, 1084.0, 3250.0], HARMONIC_1_TO_8, 3250.0, 1.6, 8.6, (11.5, 1.9), 2.5, "3.875 in bridge spacing shifting first comb notch to 542 Hz for punchy Texas-blues rhythm bark"),
    prior!("fender_strat_vintage_bridge_alnico5", "Vintage Fender Stratocaster Alnico V Slanted Bridge Pickup", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_14), MeasuredSpecimen, "Zollner (Ch. 5.1); Lemme (2013); Tillman (2002)", (82.41, 1396.9), &[637.0, 1274.0, 3150.0], HARMONIC_1_TO_8, 3150.0, 1.65, 9.0, (11.8, 1.95), 2.5, "1.625 in bridge proximity emphasizing 637-3150 Hz twang while slanted coil warms high E4"),
    prior!("fender_strat_pos4_neck_mid_quack", "Fender Stratocaster Pos 4 Neck+Middle Parallel Quack", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_14), MeasuredSpecimen, "Tillman (2002) Cosine Dual-Pickup Interference; Zollner (Ch. 5)", (82.41, 1396.9), &[410.0, 843.5, 4200.0], HARMONIC_1_TO_8, 4200.0, 1.85, 8.4, (11.5, 1.9), 2.5, "Parallel L/2=1.25 H pushing RLC peak above 4 kHz while 2.5 in coil spacing carves 843.5 Hz hollow quack"),
    prior!("fender_strat_pos2_mid_bridge_quack", "Fender Stratocaster Pos 2 Middle+Bridge Parallel Quack", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_14), MeasuredSpecimen, "Tillman (2002); Zollner (Ch. 5)", (82.41, 1396.9), &[764.0, 934.9, 4150.0], HARMONIC_1_TO_8, 4150.0, 1.85, 8.5, (11.6, 1.92), 2.5, "2.25 in coil separation carving 934.9 Hz cosine phase notch for funky clean Nile-style rhythm cluck"),
    prior!("fender_telecaster_52_bridge_baseplate", "1952 Fender Telecaster Steel-Baseplate Bridge Pickup", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_14), MeasuredSpecimen, "Zollner (Ch. 5.1); Lemme (2013)", (82.41, 1318.5), &[590.0, 1180.0, 2950.0], HARMONIC_1_TO_8, 2950.0, 1.75, 9.2, (11.4, 1.88), 2.5, "Copper-plated steel baseplate boosting inductance to 3.0 H with brass-saddle string-through snap"),
    prior!("fender_telecaster_chrome_cover_neck", "Vintage Fender Telecaster Brass/Chrome-Cover Neck Pickup", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_14), MeasuredSpecimen, "Zollner (Ch. 5.1) Deep-Drawn Cover Eddy-Current Damping", (82.41, 1318.5), &[165.0, 330.0, 1950.0], HARMONIC_1_TO_8, 1950.0, 0.95, 7.2, (11.4, 1.88), 2.5, "Nickel-chrome plated brass cover inducing eddy-current Q damping for smoky jazz-blues neck warmth"),
    prior!("fender_jazzmaster_1meg_wide_coil", "1962 Fender Jazzmaster Wide-Flat Coil + 1 MOhm Pots", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_14), MeasuredSpecimen, "Zollner (Ch. 5); Lemme (2013)", (82.41, 1318.5), &[350.0, 880.0, 3650.0], HARMONIC_1_TO_8, 3650.0, 2.95, 9.6, (12.2, 2.15), 2.5, "Pancake-wide Alnico V bobbin loaded by 1 MOhm pots retaining high Q=2.95 surf and shoegaze jangle"),
    prior!("fender_jaguar_24inch_claw_shield", "1962 Fender Jaguar 24-Inch Scale Steel-Claw Single-Coil", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_16), PublishedModelEngineering, "Zollner (Ch. 5) Ferromagnetic Claw Focusing", (82.41, 1318.5), &[370.0, 960.0, 3550.0], HARMONIC_1_TO_8, 3550.0, 2.8, 9.4, (12.8, 2.3), 2.5, "24 in short-scale slinky tension paired with notched steel claw focusing magnetic flux"),
    prior!("gibson_les_paul_1959_paf_bridge", "1959 Gibson Les Paul Seth Lover PAF Bridge Humbucker", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_15), MeasuredSpecimen, "Zollner (Ch. 5.15); Lemme (2013)", (82.41, 1396.9), &[605.0, 1210.0, 2250.0], HARMONIC_1_TO_8, 2250.0, 1.35, 8.8, (10.2, 1.65), 2.5, "24.75 in mahogany/maple sustain, L=4.2 H series coils on 500 kOhm pots, and German-silver eddy sweetness"),
    prior!("gibson_les_paul_1959_paf_neck", "1959 Gibson Les Paul Seth Lover PAF Neck Humbucker", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_15), MeasuredSpecimen, "Zollner (Ch. 5.15); Lemme (2013)", (82.41, 1396.9), &[158.0, 315.0, 2350.0], HARMONIC_1_TO_8, 2350.0, 1.3, 8.2, (10.2, 1.65), 2.5, "3.9 H unpotted Alnico II/IV neck PAF delivering vocal flute-like woman-tone sustain"),
    prior!("gibson_les_paul_1956_p90_soapbar", "1956 Gibson Les Paul Goldtop P-90 Wide-Bobbin Soapbar", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_15), MeasuredSpecimen, "Lemme (2013); Zollner (Ch. 5) Dual-Bar-Magnet Soapbar", (82.41, 1396.9), &[520.0, 1150.0, 1880.0], HARMONIC_1_TO_8, 1880.0, 1.55, 9.5, (10.5, 1.7), 2.5, "High L=6.7 H 10000-turn flat coil over twin Alnico V bar magnets roaring with muscular 1.88 kHz midrange"),
    prior!("gibson_es335_semi_hollow_paf", "1959 Gibson ES-335 Maple-Centerblock Semi-Hollow PAF", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_15), PublishedModelEngineering, "Zollner (Ch. 7 Semi-Hollow Body-String Coupling); Lemme (2013)", (82.41, 1396.9), &[165.0, 340.0, 2280.0], HARMONIC_1_TO_8, 2280.0, 1.32, 8.9, (11.2, 1.85), 2.5, "Solid maple block surrounded by f-hole acoustic wings adding 165 Hz airy bloom to PAF sustain"),
    prior!("gibson_es175_hollow_jazz_neck", "Gibson ES-175 Hollowbody Flatwound Neck Jazz Guitar", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_19), FamilyAcousticEquation, "Zollner (Ch. 7) Hollowbody Archtop Wolf-Mode Drawdown", (82.41, 1174.7), &[138.0, 285.0, 1650.0], HARMONIC_1_TO_8, 1650.0, 1.05, 6.4, (14.5, 2.95), 2.5, "Full-depth laminated maple box and chrome-ribbon flatwound strings producing velvety bebop articulation"),
    prior!("gibson_sg_61_high_access_paf", "1961 Gibson SG Thin-Mahogany Dual-PAF Solidbody", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_15), PublishedModelEngineering, "Zollner (Ch. 5 & Ch. 7 Neck-Joint Conductance)", (82.41, 1396.9), &[580.0, 1240.0, 2380.0], HARMONIC_1_TO_8, 2380.0, 1.42, 9.1, (11.0, 1.8), 2.5, "Light double-cutaway mahogany slab shifting midrange bark upward for aggressive classic-rock bite"),
    prior!("gretsch_6120_filtertron_hollow", "Gretsch 6120 Ray Butts FilterTron Hollowbody", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_15), MeasuredSpecimen, "Lemme (2013) Low-Inductance Dual-Coil FilterTron Table", (82.41, 1318.5), &[148.0, 620.0, 4100.0], HARMONIC_1_TO_8, 4100.0, 1.7, 9.2, (13.5, 2.55), 2.5, "Low L=2.1 H narrow-aperture dual coil preserving sparkling 4.1 kHz rockabilly and country twang"),
    prior!("rickenbacker_360_12_toaster_jangle", "Rickenbacker 360/12 Alnico Toaster Twelve-String Electric", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_16), PublishedModelEngineering, "Lemme (2013) Low-Turn Alnico Rod Pickup + 0.0047 uF Cap", (82.41, 1318.5), &[480.0, 1350.0, 4650.0], HARMONIC_1_TO_8, 4650.0, 1.9, 9.8, (12.6, 2.25), 3.0, "Low-inductance 1.7 H Alnico V coils and reversed octave-course pairing creating iconic 1960s chime"),
    prior!("danelectro_alnico_lipstick_tube", "Danelectro Masonite-Hollow Brass-Tube Lipstick Single-Coil", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_15), MeasuredSpecimen, "Zollner (Ch. 5) Brass-Shell Eddy-Current Lipstick Analysis", (82.41, 1318.5), &[210.0, 740.0, 3450.0], HARMONIC_1_TO_8, 3450.0, 1.25, 8.7, (13.8, 2.65), 2.5, "Alnico bar wrapped inside surplus brass tube over hollow Masonite frame yielding scooped slide grit"),
    prior!("modern_high_gain_ceramic_humbucker", "Modern High-Output Ceramic Bridge Humbucker (14.5 kOhm)", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_16), MeasuredSpecimen, "Lemme (2013) High-Inductance Ceramic Humbucker Benchmark", (65.41, 1568.0), &[480.0, 1180.0, 1550.0], HARMONIC_1_TO_8, 1550.0, 1.48, 7.8, (10.0, 1.6), 2.0, "Heavy L=8.5 H 44-AWG winding concentrating energy into 1.55 kHz vocal lead saturation"),
    prior!("active_emg81_low_z_blade_pickup", "Active Low-Impedance Differential Preamp Blade Humbucker", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_16), PublishedModelEngineering, "Lemme (2013) Active Op-Amp Decoupled Pickup Transfer Function", (55.0, 1568.0), &[720.0, 2600.0], HARMONIC_1_TO_8, 2600.0, 0.9, 7.5, (10.0, 1.58), 2.0, "Internal op-amp buffer isolating coil from guitar cable capacitance for tight drop-tuned articulation"),
    prior!("fender_precision_bass_62_split_coil", "1962 Fender Precision Bass 34-Inch Split-Coil Series", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_26), MeasuredSpecimen, "Lemme (2013); GuitarNutz Measured Bass Inductance Benchmark", (41.2, 392.0), &[140.0, 460.0, 2100.0], HARMONIC_1_TO_8, 2100.0, 1.45, 8.6, (9.8, 1.55), 2.5, "34 in scale series-wired split Alnico V coils (L=5.4 H) delivering authoritative Motown and rock low-mid punch"),
    prior!("fender_jazz_bass_both_coils_scoop", "Fender Jazz Bass Dual-Single-Coil Parallel Mid-Scoop", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_26), MeasuredSpecimen, "Tillman (2002) Dual-Pickup Comb; Measured J-Bass L=3.3 H Table", (41.2, 440.0), &[110.0, 480.0, 3100.0], HARMONIC_1_TO_8, 3100.0, 1.65, 9.2, (9.8, 1.55), 2.5, "Parallel neck+bridge single-coils carving 480 Hz phase scoop while extending sub-bass and slap snap"),
    prior!("fender_jazz_bass_bridge_solo_jaco", "Fretless Fender Jazz Bass Bridge Pickup Solo", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_25), PublishedModelEngineering, "Tillman (2002) Close-Bridge Bass Comb", (41.2, 523.25), &[310.0, 1120.0, 2830.0], HARMONIC_1_TO_8, 2830.0, 1.55, 9.0, (10.4, 1.7), 2.5, "Epoxy-fingerboard fretless growl focused by soloed 3.5 H bridge coil near 1.1-2.8 kHz"),
    prior!("music_man_stingray_parallel_alnico", "Music Man StingRay Parallel Alnico Humbucker + Preamp", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_26), PublishedModelEngineering, "Leo Fender 1976 Parallel Low-L Active Bass Specification", (41.2, 440.0), &[125.0, 820.0, 3800.0], HARMONIC_1_TO_8, 3800.0, 1.7, 9.8, (9.9, 1.58), 2.5, "Large pole-piece coils wired in parallel (L=1.5 H) into active 2-band EQ for glassy funk-pop sizzle"),
    prior!("hofner_500_1_hollow_violin_bass", "Hofner 500/1 30-Inch Short-Scale Hollowbody Violin Bass", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_38), FamilyAcousticEquation, "Zollner (Ch. 7) Short-Scale Hollow Bass Envelope", (41.2, 329.63), &[118.0, 240.0, 1350.0], HARMONIC_1_TO_8, 1350.0, 1.05, 6.5, (14.2, 3.1), 3.0, "30 in short scale, hollow spruce/maple violin box, and flatwound strings yielding woody McCartney thump"),
    prior!("rickenbacker_4001_horseshoe_bass", "Rickenbacker 4001 33.25-Inch Neck-Through Dual-Coil Bass", ElectricGuitarsAndBasses, StiffStringFletcher(0.000_24), PublishedModelEngineering, "Lemme (2013) Low-Inductance High-Resonance Bass Pickups", (41.2, 440.0), &[135.0, 980.0, 3500.0], HARMONIC_1_TO_8, 3500.0, 1.75, 9.6, (9.5, 1.5), 2.5, "Maple neck-through sustain and high-pass-capped bridge pickup delivering piano-wire progressive-rock clank"),
    prior!("boehm_1847_unsw_pearl_concert_flute", "Theobald Boehm 1847 / UNSW Pearl PF-661 Concert Flute", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, MeasuredSpecimen, "Wolfe, Smith, Tann & Fletcher (2001, JSV 243:127); UNSW Z(f)", (246.94, 2349.3), &[261.6, 800.0, 2050.0], HARMONIC_1_TO_8, 2050.0, 0.35, 7.4, (0.0, 18.0), 4.0, "19 mm tube tapering parabolically to 17 mm at 17.35 mm cork, playing at Z(f) minima above 800 Hz formant"),
    prior!("powell_14k_gold_heavy_wall_flute", "Verne Q. Powell 14K Rose-Gold Heavy-Wall Concert Flute", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, PublishedModelEngineering, "Coltman (1971, JASA 49:520 Flute Material & Chimneys)", (246.94, 2349.3), &[261.6, 760.0, 1980.0], HARMONIC_1_TO_8, 1980.0, 0.38, 7.8, (0.0, 17.5), 3.5, "Deeper gold riser chimneys increasing tonehole inertance for darker lower-formant orchestral core"),
    prior!("orchestral_grenadilla_conical_piccolo", "Conical Grenadilla-Wood Orchestral Piccolo", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Fletcher & Rossing (1998, Ch. 16.4 Conical Piccolo)", (587.33, 4186.0), &[1150.0, 2450.0, 3650.0], HARMONIC_1_TO_8, 3650.0, 0.42, 8.2, (0.0, 22.0), 5.0, "Reverse-conical wooden body taming shrill high-register whistle while projecting above full orchestra"),
    prior!("boehm_alto_flute_in_g", "Boehm 26 mm Wide-Bore Concert Alto Flute in G", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Wolfe & Smith (UNSW Alto Flute Impedance Compendium)", (196.0, 1568.0), &[540.0, 1450.0], HARMONIC_1_TO_8, 1450.0, 0.33, 6.8, (0.0, 16.0), 4.5, "Wide 26 mm bore relative to toneholes lowering cutoff to 1.45 kHz for smoky velvet low register"),
    prior!("boehm_bass_flute_in_c", "Boehm 32 mm J-Headjoint Concert Bass Flute in C", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Wolfe & Smith (UNSW Flute Family Scaling)", (130.81, 1046.5), &[380.0, 1080.0], HARMONIC_1_TO_8, 1080.0, 0.3, 6.2, (0.0, 15.0), 5.0, "146 cm folded cylindrical tube emphasizing breathy fundamental and soft second-harmonic halo"),
    prior!("baroque_one_key_boxwood_traverso", "Hotteterre One-Key Conical Boxwood Baroque Traverso", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, MeasuredSpecimen, "Wolfe & Smith (UNSW Historical Traverso vs Boehm Study)", (277.18, 1975.5), &[680.0, 1380.0], HARMONIC_1_TO_8, 1380.0, 0.32, 6.5, (0.0, 19.0), 6.0, "Small finger-sized toneholes on conical boxwood bore dropping fc to 1.38 kHz for gentle veiled sweetness"),
    prior!("rottenburgh_alto_boxwood_recorder", "Rottenburgh Baroque Boxwood Alto Fipple Recorder in F", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Fletcher & Rossing (1998, Ch. 16.7 Recorder Jet-Labium Drive)", (349.23, 2093.0), &[880.0, 1760.0], HARMONIC_1_TO_8, 1950.0, 0.29, 4.5, (0.0, 24.0), 5.0, "Fixed windway fipple geometry locking low air-jet bloom with strong fundamental and third-harmonic purity"),
    prior!("japanese_jiari_bamboo_shakuhachi", "1.8-Shaku Root-Bamboo Jiari Concert Shakuhachi", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, MeasuredSpecimen, "Ando & Ohyagi (1985); Wolfe & Smith (UNSW Shakuhachi)", (293.66, 1760.0), &[620.0, 1780.0, 2900.0], HARMONIC_1_TO_8, 1780.0, 0.46, 9.5, (0.0, 16.0), 8.0, "Utaguchi blowing edge and five large open finger holes allowing huge meri/kari pitch bends and breath roar"),
    prior!("andean_closed_bamboo_siku_panpipe", "Andean Closed-End Bamboo Siku Panpipe", WoodwindsAndFreeReeds, CylindricalClosedOdd, FamilyAcousticEquation, "Fletcher & Rossing (1998, Quarter-Wave Stopped Pipes)", (196.0, 1760.0), &[392.0, 1176.0, 1960.0], CLARINET_ODD_MODES, 2200.0, 0.34, 6.4, (0.0, 25.0), 6.0, "Stopped bamboo cylinders producing pure 1:3:5 odd-harmonic spectrum accompanied by edge-jet air chiff"),
    prior!("irish_brass_d_tin_whistle", "Cylindrical Brass High-D Irish Fipple Tin Whistle", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Benade (1976) Six-Hole Fipple Flute Lattice", (587.33, 2349.3), &[1175.0, 2450.0], HARMONIC_1_TO_8, 2550.0, 0.38, 6.0, (0.0, 24.0), 6.0, "Narrow 12 mm brass bore facilitating effortless octave overblow and crisp fingered cran ornaments"),
    prior!("buffet_crampon_r13_bb_clarinet", "Buffet Crampon R13 14.62 mm Polycylindrical Bb Clarinet", WoodwindsAndFreeReeds, CylindricalClosedOdd, MeasuredSpecimen, "Dickens, France, Smith & Wolfe (2007, AA 35:17); UNSW Archive", (146.83, 1864.7), &[440.0, 1500.0, 2350.0], CLARINET_ODD_MODES, 1500.0, 0.48, 8.8, (0.0, 17.0), 4.0, "Robert Carree polycylindrical grenadilla bore with 3:1 odd Chalumeau modes and 1.5 kHz tonehole cutoff"),
    prior!("buffet_crampon_r13_a_clarinet", "Buffet Crampon R13 14.65 mm Orchestral Clarinet in A", WoodwindsAndFreeReeds, CylindricalClosedOdd, PublishedModelEngineering, "UNSW Clarinet Scaling; Meyer (2009)", (138.59, 1760.0), &[415.0, 1420.0, 2220.0], CLARINET_ODD_MODES, 1420.0, 0.47, 8.6, (0.0, 16.5), 4.0, "Slightly longer wider-proportioned A bore lowering tonehole cutoff to 1.42 kHz for autumnal Brahms warmth"),
    prior!("german_oehler_system_bb_clarinet", "German Oehler-System Thick-Wall Grenadilla Bb Clarinet", WoodwindsAndFreeReeds, CylindricalClosedOdd, FamilyAcousticEquation, "Meyer (2009, German vs French Clarinet Formants)", (146.83, 1864.7), &[390.0, 1340.0, 2100.0], CLARINET_ODD_MODES, 1340.0, 0.45, 8.2, (0.0, 16.5), 4.0, "Closer reed-lay and narrower bore vent holes concentrating dark covered woodwind core below 1.35 kHz"),
    prior!("orchestral_eb_sopranino_clarinet", "Orchestral Eb Sopranino Clarinet", WoodwindsAndFreeReeds, CylindricalClosedOdd, FamilyAcousticEquation, "Benade (1976); Meyer (2009)", (196.0, 2349.3), &[620.0, 2150.0, 3200.0], CLARINET_ODD_MODES, 2150.0, 0.54, 9.2, (0.0, 19.0), 5.0, "Scaled-up 2.15 kHz tonehole cutoff giving incisive Berlioz and Mahler high-woodwind penetration"),
    prior!("buffet_prestige_low_c_bass_clarinet", "Buffet Prestige Low-C Grenadilla Bass Clarinet", WoodwindsAndFreeReeds, CylindricalClosedOdd, FamilyAcousticEquation, "Wolfe & Smith (UNSW Bass Clarinet); Meyer (2009)", (58.27, 880.0), &[220.0, 880.0, 1450.0], CLARINET_ODD_MODES, 880.0, 0.51, 8.9, (0.0, 13.5), 4.5, "Sub-60 Hz cylindrical reed bore generating subterranean woody odd-harmonic growl below 880 Hz cutoff"),
    prior!("selmer_mark_vi_alto_saxophone", "Henri Selmer Paris Mark VI Eb Alto Saxophone", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, MeasuredSpecimen, "Lefebvre & Scavone (2011, McGill CAML); UNSW Sax Archive", (138.59, 1108.7), &[420.0, 1150.0, 2150.0], HARMONIC_1_TO_8, 1950.0, 0.59, 9.8, (0.0, 15.5), 8.0, "1.58 deg brass cone with vocal 1.15 kHz formant and megaphone high-frequency radiation damping"),
    prior!("selmer_mark_vi_tenor_saxophone", "Henri Selmer Paris Mark VI Bb Tenor Saxophone", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, MeasuredSpecimen, "Chen, Smith & Wolfe (2009, AA 37:18)", (103.83, 880.0), &[340.0, 980.0, 1850.0], HARMONIC_1_TO_8, 1850.0, 0.6, 10.2, (0.0, 14.5), 10.0, "1.52 deg conical bore holding 2:1 octave impedance alignment within +/-10c with husky sub-tone to fortissimo edge"),
    prior!("selmer_sa80_soprano_saxophone", "Henri Selmer Paris Super Action 80 Straight Soprano Sax", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, MeasuredSpecimen, "Chen, Smith & Wolfe (2009, UNSW Soprano Compendium)", (207.65, 1480.0), &[650.0, 1450.0, 2450.0], HARMONIC_1_TO_8, 2350.0, 0.61, 9.6, (0.0, 16.5), 8.0, "Wide 1.74 deg half-angle straight brass cone merging oboe-like nasal focus with single-reed flexibility"),
    prior!("selmer_low_a_baritone_saxophone", "Henri Selmer Paris Low-A Eb Baritone Saxophone", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Benade (1976) Large-Cone Reed Lattice", (55.0, 587.33), &[210.0, 680.0, 1420.0], HARMONIC_1_TO_8, 1420.0, 0.63, 10.4, (0.0, 13.0), 8.0, "Coiled upper bow and large brass flare delivering punchy low-A 55 Hz reed bite"),
    prior!("loree_royal_ak_conservatory_oboe", "F. Loree Royal AK-Bore French Conservatory Oboe", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, MeasuredSpecimen, "Wolfe & Smith (UNSW Bore Angle Database); Meyer (2009)", (233.08, 1661.2), &[1100.0, 2750.0], HARMONIC_1_TO_8, 1650.0, 0.62, 8.8, (0.0, 17.5), 5.0, "Narrow 0.71 deg double-reed grenadilla cone concentrating energy into constant 1.1 kHz vocalic formant"),
    prior!("loree_pear_bulb_english_horn", "F. Loree Cor Anglais in F (Pear-Shaped Liebesfuss Bell)", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Benade (1976); Meyer (2009, English Horn Cavity Formant)", (164.81, 1174.7), &[920.0, 2150.0], HARMONIC_1_TO_8, 1380.0, 0.58, 8.4, (0.0, 16.5), 5.0, "Pear-shaped Liebesfuss bell Helmholtz cavity creating plaintive 920 Hz pastoral melancholy"),
    prior!("heckel_german_system_bassoon", "Wilhelm Heckel German-System Folding-Bore Bassoon", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, MeasuredSpecimen, "Grothe & Kob (2021, JASA 150:398); UNSW Bore Angles", (58.27, 659.25), &[500.0, 1150.0, 2200.0], HARMONIC_1_TO_8, 2200.0, 0.52, 8.6, (0.0, 14.5), 5.0, "0.41 deg maple bore with long thick-wall tonehole chimneys locking invariant 500 Hz baritone formant"),
    prior!("french_buffet_system_bassoon", "Buffet Crampon French Conservatory Narrow-Bore Basson", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Grothe & Kob (2021) German vs French Bassoon Comparison", (58.27, 698.46), &[560.0, 1280.0, 2400.0], HARMONIC_1_TO_8, 2400.0, 0.55, 8.9, (0.0, 15.0), 5.0, "Slightly narrower French bore taper lifting primary formant to 560 Hz for expressive Ravel/Stravinsky high register"),
    prior!("heckel_sub_bb0_contrabassoon", "Wilhelm Heckel Orchestral Contrabassoon to Bb0", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Meyer (2009); Fletcher & Rossing (1998)", (29.14, 311.13), &[250.0, 620.0, 1350.0], HARMONIC_1_TO_8, 1350.0, 0.54, 8.4, (0.0, 12.0), 6.0, "5.5-meter folded conical reed column anchoring orchestral woodwinds down to 29.14 Hz"),
    prior!("armenian_apricot_wood_duduk", "Armenian Aged Apricot-Wood Cylindrical Broad-Reed Duduk", WoodwindsAndFreeReeds, CylindricalClosedOdd, FamilyAcousticEquation, "Benade (1976) Large Soft Double-Reed Cylindrical Pipe", (220.0, 659.25), &[440.0, 1180.0], CLARINET_ODD_MODES, 1320.0, 0.44, 7.6, (0.0, 18.0), 8.0, "Wide flattened cane double reed over cylindrical apricot tube blending clarinet odd warmth with human breath"),
    prior!("argentine_rheinische_bandoneon", "Alfred Arnold 142-Tone Zinc-Plate Tango Bandoneon", WoodwindsAndFreeReeds, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Cottingham (2011) Free-Reed Bellows Pressure Coupling", (65.41, 1975.5), &[540.0, 1380.0, 2650.0], HARMONIC_1_TO_8, 2700.0, 0.57, 8.5, (0.0, 20.0), 3.0, "Unchambered steel tongues riveted to heavy zinc frames in thin wood case for biting Piazzolla swell"),
    prior!("bach_stradivarius_180s37_bb_trumpet", "Vincent Bach Stradivarius 180S37 ML-Bore Bb Trumpet", BrassInstruments, ConicalOrOpenHarmonic, MeasuredSpecimen, "Myers et al. (2012, JASA 131:678); Campbell, Gilbert & Myers (2021)", (164.81, 1174.7), &[1150.0, 1450.0, 2600.0], HARMONIC_1_TO_8, 1450.0, 0.72, 13.5, (0.0, 18.0), 3.5, "11.65 mm bore and #37 Bessel bell with high brassiness B=0.72 driving bright fortissimo shockwave bloom"),
    prior!("bach_stradivarius_229_25h_c_trumpet", "Vincent Bach 229/25H Symphonic C Trumpet", BrassInstruments, ConicalOrOpenHarmonic, PublishedModelEngineering, "Myers et al. (2012) Orchestral C-Trumpet Bore Brassiness", (185.0, 1318.5), &[1240.0, 1560.0, 2800.0], HARMONIC_1_TO_8, 1560.0, 0.74, 13.8, (0.0, 18.5), 3.5, "Shorter 11.74 mm large-bore C tubing giving cleaner symphonic orchestral penetration"),
    prior!("schilke_p5_4_four_valve_piccolo_trumpet", "Schilke P5-4 Four-Valve High Bb/A Baroque Piccolo Trumpet", BrassInstruments, ConicalOrOpenHarmonic, PublishedModelEngineering, "Campbell, Gilbert & Myers (2021, Science of Brass Instruments)", (311.13, 1760.0), &[1650.0, 2250.0, 3800.0], HARMONIC_1_TO_8, 2250.0, 0.76, 13.2, (0.0, 20.0), 4.0, "Half-length 11.43 mm bore shifting impedance peaks an octave upward for effortless Brandenburg clarino"),
    prior!("monette_heavy_raja_jazz_trumpet", "Heavyweight Wide-Throat Constant-Pitch-Center Jazz Trumpet", BrassInstruments, ConicalOrOpenHarmonic, PublishedModelEngineering, "Campbell et al. (2021) Heavy-Wall Mouthpiece-Leadpipe Coupling", (164.81, 1396.9), &[980.0, 1360.0, 2350.0], HARMONIC_1_TO_8, 1360.0, 0.66, 12.2, (0.0, 17.0), 3.0, "Heavy wall mass and open throat resisting pitch sag while keeping loud upper-register ballad notes dark"),
    prior!("viennese_rotary_valve_bb_trumpet", "Heckel/Lechner German-Viennese Rotary-Valve Bb Trumpet", BrassInstruments, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Myers et al. (2012) Rotary Conical-Leadpipe Trumpet Cohort", (164.81, 1174.7), &[1050.0, 1380.0, 2400.0], HARMONIC_1_TO_8, 1380.0, 0.68, 12.6, (0.0, 17.5), 3.5, "Longer conical mouthpipe before rotary cluster blending seamlessly into Bruckner and Strauss horn sections"),
    prior!("harmon_stem_out_miles_muted_trumpet", "Bb Trumpet + Stem-Out Aluminum Harmon Wah-Mute", BrassInstruments, ConicalOrOpenHarmonic, MeasuredSpecimen, "Sluchin & Caussé (1991); POMA (2023, 50:035005 Brass Mute Directivity)", (164.81, 1174.7), &[1850.0, 2950.0, 4400.0], HARMONIC_1_TO_8, 2950.0, 0.78, 14.2, (0.0, 20.0), 4.0, "Cork-sealed aluminum Helmholtz mute suppressing <800 Hz fundamental while igniting 1.8-4.5 kHz metallic sizzle"),
    prior!("besson_sovereign_928_shepherds_cornet", "Besson Sovereign 928 Shepherd's-Crook Bb Brass-Band Cornet", BrassInstruments, ConicalOrOpenHarmonic, MeasuredSpecimen, "Myers et al. (2010, HAL-00475592 Cornet Brassiness Cohort)", (164.81, 1174.7), &[980.0, 1320.0, 2200.0], HARMONIC_1_TO_8, 1320.0, 0.61, 11.4, (0.0, 18.0), 3.5, "Earlier conical expansion lowering brassiness to B=0.61 for lyrical British brass-band cantabile"),
    prior!("couesnon_monopole_conical_flugelhorn", "Couesnon Monopole French Rose-Brass Conical Flugelhorn", BrassInstruments, ConicalOrOpenHarmonic, MeasuredSpecimen, "Myers et al. (2010, HAL-00475592 Flugelhorn B=0.43..0.56)", (164.81, 987.77), &[740.0, 1080.0, 1750.0], HARMONIC_1_TO_8, 1080.0, 0.48, 9.2, (0.0, 17.0), 4.0, "Wide conical bore and deep V-cup mouthpiece minimizing wave steepening (B=0.48) for velvety jazz warmth"),
    prior!("historical_baroque_natural_trumpet", "Eight-Foot Valveless Baroque Natural Trumpet in D", BrassInstruments, ConicalOrOpenHarmonic, MeasuredSpecimen, "Myers et al. (2012) Natural Trumpet High-Brassiness Benchmark", (146.83, 1174.7), &[1180.0, 1620.0, 2950.0], HARMONIC_1_TO_8, 1620.0, 0.81, 14.8, (0.0, 19.0), 4.5, "2.4-meter cylindrical brass yard giving highest brassiness B=0.81 and silvery 8th-to-16th harmonic ring"),
    prior!("conn_88h_rose_brass_tenor_trombone", "C. G. Conn 88H .547-Inch Rose-Brass Symphonic Tenor Trombone", BrassInstruments, ConicalOrOpenHarmonic, MeasuredSpecimen, "Myers et al. (2010/2012); Hirschberg et al. (1996, JASA 99:1754)", (58.27, 698.46), &[520.0, 880.0, 1650.0], HARMONIC_1_TO_8, 880.0, 0.73, 13.4, (0.0, 15.5), 3.5, "13.89 mm bore and 8.5 in high-copper rose-brass bell balancing warm mp chorale with cuivré ff roar"),
    prior!("bach_42b_yellow_brass_tenor_trombone", "Vincent Bach 42B .547-Inch Yellow-Brass Tenor Trombone", BrassInstruments, ConicalOrOpenHarmonic, MeasuredSpecimen, "Myers et al. (2012); Edinburgh BIAS Trombone Benchmark", (58.27, 698.46), &[560.0, 920.0, 1780.0], HARMONIC_1_TO_8, 920.0, 0.75, 13.8, (0.0, 15.5), 3.5, "One-piece yellow-brass 8.5 in bell with cooperative mode-locked 58.27 Hz Bb1 pedal and brilliant ff edge"),
    prior!("king_2b_small_bore_lead_jazz_trombone", "King 2B Liberty .481/.491-Inch Dual-Bore Lead Jazz Trombone", BrassInstruments, ConicalOrOpenHarmonic, PublishedModelEngineering, "Myers et al. (2010) Narrow-Bore +10% Brassiness Scaling Law", (58.27, 783.99), &[640.0, 1050.0, 2150.0], HARMONIC_1_TO_8, 1050.0, 0.79, 14.4, (0.0, 16.5), 3.5, "Narrow dual-bore slide raising Myers brassiness to 0.79 for laser-focused big-band lead projection"),
    prior!("bach_50b3_independent_bass_trombone", "Vincent Bach 50B3 .562-Inch 9.5-Inch-Bell Bass Trombone", BrassInstruments, ConicalOrOpenHarmonic, PublishedModelEngineering, "Campbell, Gilbert & Myers (2021) Bass Trombone Flare Cutoff", (38.89, 523.25), &[380.0, 740.0, 1480.0], HARMONIC_1_TO_8, 740.0, 0.71, 13.6, (0.0, 14.0), 3.5, "14.27 mm bore and 9.5 in bell unleashing brassy shockwave rattle down to contra F1 and Eb1 pedals"),
    prior!("renaissance_voigt_tenor_sackbut", "Jurgen Voigt Early-Baroque Narrow-Bell Tenor Sackbut", BrassInstruments, ConicalOrOpenHarmonic, MeasuredSpecimen, "Myers et al. (2010) Voigt Sackbut B=0.76 Measurement", (58.27, 587.33), &[480.0, 820.0, 1520.0], HARMONIC_1_TO_8, 820.0, 0.76, 11.8, (0.0, 16.5), 4.0, "Gently flaring thin-walled bell blending vocally with Renaissance choir and cornett ensembles"),
    prior!("alexander_103_gold_brass_double_horn", "Gebr. Alexander Model 103 Gold-Brass F/Bb Double French Horn", BrassInstruments, ConicalOrOpenHarmonic, MeasuredSpecimen, "Myers et al. (2012, JASA 131:678); BIAS Horn Archive", (61.74, 698.46), &[340.0, 750.0, 1350.0], HARMONIC_1_TO_8, 780.0, 0.45, 10.6, (0.0, 14.5), 4.0, "12.1 mm tapered bore and 310 mm hand-stopped bell transitioning from noble dark warmth to Mahlerian brass"),
    prior!("conn_8d_kruspe_nickel_silver_horn", "C. G. Conn 8D Kruspe Large-Throat Nickel-Silver Double Horn", BrassInstruments, ConicalOrOpenHarmonic, PublishedModelEngineering, "Campbell et al. (2021) Wide-Throat American Film-Score Horn", (61.74, 698.46), &[315.0, 710.0, 1280.0], HARMONIC_1_TO_8, 740.0, 0.42, 10.0, (0.0, 14.0), 4.0, "Wide nickel-silver bell throat delivering broad dark cinematic Hollywood horn-section power"),
    prior!("vienna_pumpenventil_single_f_horn", "Wiener Pumpenhorn Single-F Long-Bore Vienna Horn", BrassInstruments, ConicalOrOpenHarmonic, MeasuredSpecimen, "Widholm (MDW Vienna BIAS Pumpenhorn Slur & Brassiness Study)", (61.74, 698.46), &[360.0, 790.0, 1460.0], HARMONIC_1_TO_8, 800.0, 0.51, 11.4, (0.0, 15.0), 4.0, "Full 3.7 m narrow F-tubing and double-piston Pumpenventile producing liquid legato slurs and golden ring"),
    prior!("bayreuth_bb_f_wagner_tuba", "Gebr. Alexander Oval Conical Bayreuth Wagner Tuba", BrassInstruments, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Myers et al. (2012) Saxhorn vs Horn Conical Brassiness", (58.27, 587.33), &[310.0, 660.0, 1220.0], HARMONIC_1_TO_8, 700.0, 0.44, 10.2, (0.0, 14.0), 4.5, "Horn mouthpiece driving broader oval euphonium-like taper for solemn Ring-Cycle nobility"),
    prior!("besson_sovereign_be967_euphonium", "Besson Sovereign BE967 .590-Inch Compensating Euphonium", BrassInstruments, ConicalOrOpenHarmonic, MeasuredSpecimen, "Myers et al. (2010/2012, Euphonium Cohort B=0.37..0.47)", (46.25, 587.33), &[290.0, 620.0, 1120.0], HARMONIC_1_TO_8, 660.0, 0.42, 9.0, (0.0, 14.0), 3.5, "14.98 mm wide conical bore and 304 mm bell delivering dark cello-like brass warmth without harsh edge"),
    prior!("italian_verdi_f_contrabass_cimbasso", "Italian Five-Valve Cylindrical Contrabass Verdi Cimbasso", BrassInstruments, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Myers et al. (2012) Contrabass Valve-Trombone Brassiness", (32.7, 349.23), &[240.0, 580.0, 1280.0], HARMONIC_1_TO_8, 620.0, 0.72, 13.8, (0.0, 13.0), 4.0, "Forward-facing cylindrical contrabass trombone bore giving snarling operatic floor bite under trombones"),
    prior!("b_and_s_pt6_rotary_f_solo_tuba", "B&S Perantucci Six-Rotary-Valve German Solo Bass F Tuba", BrassInstruments, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Myers et al. (2012); Campbell et al. (2021) Bass Tuba Cutoff", (43.65, 440.0), &[210.0, 480.0, 920.0], HARMONIC_1_TO_8, 480.0, 0.38, 8.8, (0.0, 12.5), 4.0, "19-21 mm graduated rotary F bore combining agile solo upper clarity with firm symphonic low register"),
    prior!("york_style_6_4_cc_contrabass_tuba", "Chicago-York Style 6/4 Grand Orchestral CC Contrabass Tuba", BrassInstruments, ConicalOrOpenHarmonic, FamilyAcousticEquation, "Campbell, Gilbert & Myers (2021, Tuba ~75-380 Hz Flare)", (29.14, 349.23), &[145.0, 360.0, 740.0], HARMONIC_1_TO_8, 380.0, 0.33, 8.2, (0.0, 11.5), 4.0, "Massive 500 mm pancake bell and wide conical bugle wrapping the entire orchestra in organ-pedal fundamental"),
    prior!("concert_5octave_rosewood_marimba", "Five-Octave Honduras Rosewood Arch-Undercut Concert Marimba", TunedAndAcousticPercussion, UndercutArchBar, MeasuredSpecimen, "Bork (1995); Rossing (2000); Soares et al. (2022)", (65.41, 2093.0), &[261.6, 1046.5, 2616.3], MARIMBA_ARCH_MODES, 2800.0, 0.38, 8.4, (22.0, 4.5), 2.0, "Parabolic arch undercut locking first three modes to 1:4:10 over quarter-wave tubular resonators"),
    prior!("motorized_aluminum_jazz_vibraphone", "Deagan/Musser Aluminum-Alloy Arch-Undercut Vibraphone", TunedAndAcousticPercussion, UndercutArchBar, MeasuredSpecimen, "Rossing (2000); Moore / UPF Bar-Resonator Coupling", (174.61, 1568.0), &[261.6, 1046.5, 2616.3], MARIMBA_ARCH_MODES, 2900.0, 0.35, 7.6, (8.5, 1.4), 2.0, "Tempered aluminum 1:4:10 bars with pedal damper and rotating resonator-fan amplitude/timbre tremolo"),
    prior!("orchestral_rosewood_quint_xylophone", "Orchestral Quint-Tuned Honduras Rosewood Xylophone", TunedAndAcousticPercussion, UndercutArchBar, MeasuredSpecimen, "Rossing (2000, Ch. 5 Xylophone 1:3:6 Undercut)", (349.23, 4186.0), &[523.3, 1569.8, 3139.5], XYLOPHONE_QUINT_MODES, 3600.0, 0.48, 9.2, (42.0, 9.5), 2.5, "Shallow arch tuning second mode to a twelfth (1:3:6) so closed tube boosts both fundamental and third partial"),
    prior!("west_african_gourd_calabash_balafon", "Mandinka Gourd-Resonated Mirliton-Buzz Rosewood Balafon", TunedAndAcousticPercussion, UndercutArchBar, FamilyAcousticEquation, "Rossing (2000, African Xylophones & Sympathetic Membrane Buzz)", (196.0, 1760.0), &[293.7, 940.0, 2450.0], XYLOPHONE_QUINT_MODES, 2650.0, 0.56, 9.6, (30.0, 6.8), 8.0, "Kiln-cured rosewood slats over calabash gourds fitted with spider-silk mirliton buzzing membranes"),
    prior!("orchestral_high_carbon_glockenspiel", "Orchestral High-Carbon Steel Free-Bar Glockenspiel", TunedAndAcousticPercussion, UndercutArchBar, MeasuredSpecimen, "Rossing (2000) Uniform Rectangular Free-Bar 1:2.72:5.30 Modes", (783.99, 4186.0), &[1046.5, 2846.5, 5546.0], FREE_BAR_GLOCK_MODES, 5600.0, 0.32, 7.8, (12.0, 1.95), 2.0, "Un-undercut dense steel bars ringing with crystalline inharmonic Euler-Bernoulli overtones"),
    prior!("antique_bronze_2octave_crotales", "Cast-Bronze Center-Mounted Orchestral Antique Crotales", TunedAndAcousticPercussion, UndercutArchBar, FamilyAcousticEquation, "Rossing (2000, Ch. 9 Tuned Circular Bronze Disks)", (1046.5, 4186.0), &[1318.5, 3876.0, 7515.0], FREE_BAR_GLOCK_MODES, 6200.0, 0.3, 7.5, (7.2, 1.15), 2.0, "Thick center-bolted bronze disks sustaining pure shimmering two-octave bell pitch"),
    prior!("deagan_orchestral_brass_tubular_chimes", "Deagan 38 mm Brass Orchestral Tubular Bells / Chimes", TunedAndAcousticPercussion, FreeTubeVirtualPitch, MeasuredSpecimen, "Rossing (2000, Ch. 10 Tubular Bells Modes 4:5:6 = 81:121:169)", (261.63, 1046.5), &[523.3, 781.8, 1091.6, 1460.0], TUBULAR_CHIME_MODES, 2850.0, 0.44, 8.8, (9.5, 1.35), 2.5, "Free-free hollow brass tube whose flexural modes 4, 5, and 6 align near 2:3:4 to evoke missing-fundamental strike pitch"),
    prior!("dresden_copper_air_loaded_pedal_timpani", "Dresden Parabolic Copper-Kettle Air-Loaded Pedal Timpani", TunedAndAcousticPercussion, AirLoadedKettleMembrane, MeasuredSpecimen, "Christian, Davis, Tubis & Rossing (1984, JASA 76:1336)", (73.42, 220.0), &[110.0, 165.0, 220.0, 275.0], TIMPANI_AIR_LOADED_MODES, 680.0, 0.49, 9.4, (11.0, 2.1), 3.0, "Enclosed copper kettle air-mass shifting preferred (m,1) Bessel membrane modes into harmonic 1:1.50:2.00:2.50"),
    prior!("baroque_calfskin_shallow_kettle_timpani", "Baroque Calfskin-Head Shallow-Kettle Cavalry Timpani", TunedAndAcousticPercussion, AirLoadedKettleMembrane, FamilyAcousticEquation, "Rossing (2000) Calfskin vs Mylar Damping & Kettle Depth", (98.0, 196.0), &[130.8, 198.0, 263.0], TIMPANI_AIR_LOADED_MODES, 760.0, 0.52, 9.8, (16.5, 3.6), 4.0, "Wooden mallets on organic calfskin over smaller copper bowls producing crisp articulatory classical bark"),
    prior!("hemony_1650_25sector_carillon_bell", "Francois & Pieter Hemony 25-Sector Minor-Third Carillon Bell", TunedAndAcousticPercussion, CarillonBellShell, MeasuredSpecimen, "Lehr (1965/1987); Rossing & Perrin (1987)", (130.81, 2093.0), &[261.6, 523.3, 627.9, 784.9, 1046.5], HEMONY_CARILLON_MODES, 3200.0, 0.41, 8.2, (7.5, 0.95), 3.0, "Inside-lathe tuned hum, prime, minor-third tierce, quint, and nominal locked to 0.5:1.0:1.2:1.5:2.0 within +/-3c"),
    prior!("english_whitechapel_change_ringing_bell", "Whitechapel Full-Circle Cast-Bronze English Tower Bell", TunedAndAcousticPercussion, CarillonBellShell, FamilyAcousticEquation, "Rossing & Perrin (1987) English Peal Bell Profile", (110.0, 1046.5), &[220.0, 440.0, 528.0, 660.0, 880.0], HEMONY_CARILLON_MODES, 2900.0, 0.45, 8.6, (6.8, 0.85), 4.0, "Full-wheel swinging bronze tower bell projecting powerful nominal strike note and slow hum sustain"),
    prior!("russian_zvon_heavy_profile_church_bell", "Heavy-Soundbow Russian Zvon Cathedral Bronze Bell", TunedAndAcousticPercussion, CarillonBellShell, FamilyAcousticEquation, "Rossing (2000) Heavy-Lip Russian Bell Dispersion", (65.41, 783.99), &[110.0, 220.0, 268.0, 440.0], HEMONY_CARILLON_MODES, 2400.0, 0.5, 9.2, (5.8, 0.72), 6.0, "Unlathed thick cast-bronze soundbow struck by swinging clapper for thunderous sub-bass cathedral shimmer"),
    prior!("trinidad_low_c_tenor_lead_steelpan", "Trinidad Hammered 29-Note Low-C Tenor Lead Steelpan", TunedAndAcousticPercussion, HammeredShellFacet, MeasuredSpecimen, "Rossing, Hampton & Hansen (1996, Physics Today 49(3):24)", (261.63, 1396.9), &[523.3, 1046.5, 1569.8], STEELPAN_FACET_MODES, 3400.0, 0.62, 10.6, (18.0, 3.2), 4.0, "Concave oil-drum facets hammered to 1:2:3 octave/twelfth ratios with nonlinear sympathetic neighbor-note coupling"),
    prior!("swiss_nitrided_helmholtz_handpan", "Nitrided-Steel Ding-Plus-Tonefield Helmholtz Handpan", TunedAndAcousticPercussion, HammeredShellFacet, MeasuredSpecimen, "Rossing & Morrison (2009, Handpan / Hang Acoustics)", (146.83, 880.0), &[82.0, 293.7, 587.3, 881.0], STEELPAN_FACET_MODES, 2150.0, 0.48, 8.8, (12.5, 2.05), 3.0, "Dimpled elliptical tonefields tuned 1:2:3 over an 82 Hz bottom Gu Helmholtz port"),
    prior!("delhi_syahi_harmonic_dayan_tabla", "Delhi Gharana Syahi-Loaded Harmonic Dayan Tabla", TunedAndAcousticPercussion, SyahiHarmonicMembrane, MeasuredSpecimen, "Raman (1920, Nature 104:500); Ramakrishna & Sondhi (1954); Maugeais (2023)", (220.0, 440.0), &[293.7, 587.3, 881.0, 1174.7, 1468.3], TABLA_SYAHI_MODES, 2100.0, 0.54, 9.5, (16.0, 3.1), 3.5, "Concentric iron-oxide syahi mass loading nine degenerate drumhead modes into five crystal 1:2:3:4:5 harmonics"),
    prior!("copper_eccentric_syahi_bayan_drum", "Eccentric-Syahi Copper-Kettle Hindustani Bass Bayan", TunedAndAcousticPercussion, AirLoadedKettleMembrane, FamilyAcousticEquation, "Rossing (2000, Ch. 3.5 Tabla & Bayan Kettle Drums)", (65.41, 164.81), &[82.0, 164.0, 246.0], TIMPANI_AIR_LOADED_MODES, 460.0, 0.52, 9.0, (14.5, 2.85), 6.0, "Off-center black syahi patch allowing palm heel pressure to sweep bass pitch across an octave"),
    prior!("carnatic_jackwood_double_head_mridangam", "South Indian Jackwood Karanai-Loaded Harmonic Mridangam", TunedAndAcousticPercussion, SyahiHarmonicMembrane, MeasuredSpecimen, "Raman (1934, Proc. Indian Acad. Sci. A 1:179)", (130.81, 329.63), &[196.0, 392.0, 588.0, 784.0], TABLA_SYAHI_MODES, 1850.0, 0.55, 9.4, (15.5, 2.95), 3.5, "Double-headed hollowed jackwood barrel drum sharing Raman's 1:2:3:4:5 harmonic membrane alignment"),
    prior!("shona_gourd_resonated_iron_mbira", "Zimbabwean Forged-Iron Lamella Mbira Dzavadzimu", TunedAndAcousticPercussion, CantileverTineOrReed, FamilyAcousticEquation, "Rossing (2000) Variable-Thickness Forged Lamella Modes", (110.0, 1046.5), &[220.0, 1340.0, 2850.0], RHODES_CANTILEVER_MODES, 2850.0, 0.5, 8.6, (15.0, 2.6), 5.0, "Hammered-tip iron keys tuned slightly below uniform 6.27 cantilever overtone inside calabash Deze gourd"),
    prior!("javanese_bronze_boss_bonang_gong", "Central Javanese Bossed-Dome Bronze Gamelan Kettle Gong", TunedAndAcousticPercussion, CarillonBellShell, FamilyAcousticEquation, "Fletcher & Rossing (1998, Ch. 20 Gamelan Gongs)", (110.0, 880.0), &[220.0, 330.0, 440.0], TIMPANI_AIR_LOADED_MODES, 1650.0, 0.46, 8.2, (11.0, 1.85), 4.5, "Raised central bronze boss concentrating strike mass into clear octave/fifth dome pitch"),
    prior!("wuhan_chau_nonlinear_36inch_tamtam", "36-Inch Hammered B20 Bronze Chau Symphonic Tam-Tam", TunedAndAcousticPercussion, CarillonBellShell, MeasuredSpecimen, "Touze, Thomas & Chaigne (2002); Rossing & Fletcher (1983)", (45.0, 320.0), &[68.0, 142.0, 480.0, 2400.0], HEMONY_CARILLON_MODES, 3200.0, 0.85, 15.5, (4.5, 0.65), 15.0, "Von Karman thin-shell geometric nonlinearity cascading low-frequency strike energy upward over 1.5 seconds"),
    prior!("turkish_b20_hand_hammered_jazz_ride", "Hand-Hammered 22-Inch Turkish B20 Bronze Complex Jazz Ride", TunedAndAcousticPercussion, CarillonBellShell, FamilyAcousticEquation, "Chaigne, Touze & Thomas (2005) Nonlinear Cymbal Turbulence", (180.0, 1200.0), &[380.0, 920.0, 3400.0, 7800.0], HEMONY_CARILLON_MODES, 5200.0, 0.76, 12.8, (9.2, 1.45), 12.0, "Random hammer-dimple localization balancing woody stick ping with dark complex low-mid wash"),
    prior!("maple_shell_14x65_studio_snare_drum", "14x6.5-Inch North-American Maple Studio Snare Drum", TunedAndAcousticPercussion, AirLoadedKettleMembrane, MeasuredSpecimen, "Rossing, Sathoff, Wheeler & Peterson (1992, JASA 91:3526 Snare)", (135.0, 260.0), &[185.0, 295.0, 1150.0, 4200.0], TIMPANI_AIR_LOADED_MODES, 2600.0, 0.64, 10.8, (38.0, 11.5), 8.0, "Coupled batter-resonant air dipole at 185 Hz driving 20-strand steel snare-wire impact broadband snap"),
    prior!("birch_22x18_studio_kick_bass_drum", "22x18-Inch Ported Birch Studio Kick Bass Drum", TunedAndAcousticPercussion, AirLoadedKettleMembrane, FamilyAcousticEquation, "Rossing (2000, Ch. 2 Bass Drum Coupled Head Modes)", (42.0, 95.0), &[56.0, 88.0, 2850.0], TIMPANI_AIR_LOADED_MODES, 1450.0, 0.58, 9.6, (32.0, 9.2), 8.0, "56 Hz ported Helmholtz sub-punch paired with 88 Hz chest mode and 2.85 kHz beater click"),
    prior!("orchestral_36inch_calfskin_gran_cassa", "36-Inch Symphonic Double-Headed Calfskin Gran Cassa", TunedAndAcousticPercussion, AirLoadedKettleMembrane, FamilyAcousticEquation, "Fletcher & Rossing (1998, Ch. 18.4 Orchestral Bass Drum)", (30.0, 75.0), &[38.0, 64.0, 118.0], TIMPANI_AIR_LOADED_MODES, 420.0, 0.54, 9.2, (12.0, 2.15), 10.0, "36 in unported dual calfskin heads producing slow-blooming 38 Hz hall-shaking sub-fundamental"),
    prior!("caruso_heroic_spinto_tenor_voice", "Enrico Caruso Heroic Spinto Tenor Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(0.72, VocalRegisterStyle::ClassicalTenorBaritone), MeasuredSpecimen, "Prame (1994, JASA 96:1979); Ferrante (2011); Sundberg (2003)", (130.81, 523.25), &[520.0, 1150.0, 2800.0], HARMONIC_1_TO_8, 2800.0, 0.72, 14.5, (0.0, 18.0), 8.0, "6.5 Hz energetic vibrato and blazing 2.80 kHz epilarynx singer's formant cutting over unamplified orchestra"),
    prior!("pavarotti_lyric_tenor_voice", "Luciano Pavarotti Lyric-Spinto Tenor Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(0.82, VocalRegisterStyle::ClassicalTenorBaritone), MeasuredSpecimen, "Prame (1994); Ferrante (2011); Miller (2008, Resonance in Singing)", (130.81, 523.25), &[510.0, 1180.0, 2850.0], HARMONIC_1_TO_8, 2850.0, 0.82, 14.0, (0.0, 18.0), 8.0, "5.5 Hz poised vibrato, clean C5 passaggio cover turn, and ringing 2.85 kHz squillo resonance"),
    prior!("wagnerian_heldentenor_voice", "Dramatic Wagnerian Heldentenor Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(0.66, VocalRegisterStyle::ClassicalTenorBaritone), FamilyAcousticEquation, "Sundberg (2003); Titze & Worley (2009, JASA 126:1530)", (116.54, 493.88), &[480.0, 1080.0, 2580.0], HARMONIC_1_TO_8, 2580.0, 0.66, 14.8, (0.0, 17.0), 9.0, "Baritonal low-larynx pharyngeal length centering dark heroic singer's formant near 2.58 kHz"),
    prior!("coloratura_queen_of_night_soprano", "High Coloratura Soprano F1-Tracks-f0 Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(0.92, VocalRegisterStyle::ClassicalSoprano), MeasuredSpecimen, "Joliveau, Smith & Wolfe (2004, Nature 427:116)", (261.63, 1396.9), &[680.0, 1397.0, 3250.0], HARMONIC_1_TO_8, 3250.0, 0.92, 12.0, (0.0, 19.0), 8.0, "Active jaw widening locking first vocal-tract formant F1 directly onto f0 up to 1.4 kHz F6"),
    prior!("dramatic_verdi_pulpit_soprano", "Dramatic Operatic Verdi/Wagner Soprano Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(0.78, VocalRegisterStyle::ClassicalSoprano), MeasuredSpecimen, "Ferrante (2011, JASA 130:1683); Sundberg (2003)", (220.0, 1174.7), &[560.0, 1240.0, 3050.0], HARMONIC_1_TO_8, 3050.0, 0.78, 13.6, (0.0, 17.5), 10.0, "5.6 Hz wide-extent operatic vibrato combining F1-f0 tuning with dense 3.05 kHz upper shimmer"),
    prior!("lyric_mozart_soprano_voice", "Classical Lyric Soprano Inertive-Whoop Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(0.96, VocalRegisterStyle::ClassicalSoprano), MeasuredSpecimen, "Prame (1994/1997); Miller (2008)", (246.94, 1174.7), &[540.0, 1220.0, 3100.0], HARMONIC_1_TO_8, 3100.0, 0.96, 11.8, (0.0, 18.5), 7.5, "Balanced Rd=0.96 glottal closure and 6.0 Hz phrase-accelerating vibrato with pure fundamental bloom"),
    prior!("operatic_warm_mezzo_soprano", "Classical Lyric-Dramatic Mezzo-Soprano Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(0.88, VocalRegisterStyle::ClassicalSoprano), FamilyAcousticEquation, "Sundberg (2003); Miller (2008)", (196.0, 932.33), &[510.0, 1160.0, 2900.0], HARMONIC_1_TO_8, 2900.0, 0.88, 12.6, (0.0, 18.0), 8.0, "Rich 510 Hz chest-mix warmth bridged smoothly into a 2.90 kHz concert-hall formant cluster"),
    prior!("deep_classical_contralto_voice", "Classical Deep Female Contralto Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(0.85, VocalRegisterStyle::ClassicalTenorBaritone), FamilyAcousticEquation, "Sundberg (1987, Science of the Singing Voice)", (164.81, 783.99), &[470.0, 1050.0, 2720.0], HARMONIC_1_TO_8, 2720.0, 0.85, 12.2, (0.0, 17.5), 8.0, "Elongated vocal-tract resonances yielding dark cello-like alto authority across F3 to F5"),
    prior!("baroque_falsetto_countertenor", "Baroque Male Countertenor Modal-Falsetto Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(1.25, VocalRegisterStyle::StudioModal), FamilyAcousticEquation, "Sundberg & Hibi (1995) Countertenor Source-Filter Acoustics", (196.0, 783.99), &[530.0, 1280.0, 2950.0], HARMONIC_1_TO_8, 2950.0, 1.25, 10.4, (0.0, 19.0), 7.0, "Thin vocal-fold edge oscillation at Rd=1.25 retaining clean closed phase without breathy leak"),
    prior!("verdi_lyric_dramatic_baritone", "Classical Lyric-Dramatic Verdi Baritone Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(0.76, VocalRegisterStyle::ClassicalTenorBaritone), MeasuredSpecimen, "Sundberg (1974/2003); Miller (2008)", (98.0, 392.0), &[480.0, 1060.0, 2650.0], HARMONIC_1_TO_8, 2650.0, 0.76, 13.8, (0.0, 17.5), 8.0, "1:6 epilarynx-to-pharynx area ratio locking prominent 2.65 kHz baritone ring across two octaves"),
    prior!("russian_octavist_basso_profundo", "Slavonic Basso Profundo / Octavist Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(0.74, VocalRegisterStyle::ClassicalTenorBaritone), FamilyAcousticEquation, "Sundberg (1987); Titze (1994, Principles of Voice Production)", (43.65, 293.66), &[420.0, 940.0, 2350.0], HARMONIC_1_TO_8, 2350.0, 0.74, 13.0, (0.0, 16.5), 8.0, "Thick long vocal folds and 2.35 kHz dark formant cluster sustaining sub-contra G1 and C2"),
    prior!("broadway_contemporary_chest_belt", "Broadway & Pop Megaphone Belt F1-Tracks-2f0 Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(0.55, VocalRegisterStyle::ContemporaryBelt), MeasuredSpecimen, "Titze & Worley (2009, JASA 126:1530); Miller (2008)", (174.61, 698.46), &[780.0, 1560.0, 2980.0], HARMONIC_1_TO_8, 2980.0, 0.55, 15.2, (0.0, 19.0), 8.0, "Pressed-adduction Rd=0.55 and flared megaphone mouth tuning F1 just above 2f0 for brassy chest ring"),
    prior!("soul_gospel_power_head_mix_voice", "Soul & Gospel High-SPL Mixed-Register Vocal Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(0.62, VocalRegisterStyle::ContemporaryBelt), FamilyAcousticEquation, "Titze (2008, JASA 123:2733 Nonlinear Source-Filter Coupling)", (146.83, 880.0), &[660.0, 1480.0, 2950.0], HARMONIC_1_TO_8, 2950.0, 0.62, 14.4, (0.0, 18.5), 8.0, "High epilarynx inertance boosting maximum flow declination rate seamlessly across chest-to-head mix"),
    prior!("intimate_close_mic_breathy_pop_voice", "Intimate Close-Mic Breathy Studio Pop Vocal Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(1.95, VocalRegisterStyle::StudioBreathy), MeasuredSpecimen, "Fant (1995, LF Rd=1.95 Breathy Abduction); VocalSet Benchmark", (130.81, 659.25), &[490.0, 1450.0, 3400.0], HARMONIC_1_TO_8, 3400.0, 1.95, 7.2, (0.0, 21.0), 8.0, "Soft glottal return phase Rd=1.95 pairing fundamental proximity warmth with 4.8-11 kHz airy silk"),
    prior!("modern_studio_modal_lead_vocal", "Balanced Contemporary Studio Modal Lead Vocal Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(1.00, VocalRegisterStyle::StudioModal), MeasuredSpecimen, "Fant (1995, LF Rd=1.00 Modal Reference); Annotated-VocalSet", (98.0, 698.46), &[500.0, 1480.0, 2850.0], HARMONIC_1_TO_8, 2850.0, 1.0, 10.8, (0.0, 19.5), 7.0, "Canonical Fant Rd=1.00 modal wave shape ready for transparent studio dynamic bloom and de-harshing"),
    prior!("vintage_ribbon_mic_jazz_crooner", "Warm Baritone/Alto Ribbon-Mic Jazz Crooner Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(1.18, VocalRegisterStyle::StudioModal), FamilyAcousticEquation, "Fant (1995); Olson (1957) Ribbon Proximity Vocal Coupling", (87.31, 440.0), &[460.0, 1280.0, 2650.0], HARMONIC_1_TO_8, 2650.0, 1.18, 9.4, (0.0, 19.0), 7.5, "Relaxed Rd=1.18 conversational glottal closure with gentle late-onset 5.4 Hz terminal vibrato"),
    prior!("gritty_supraglottic_rock_lead_voice", "Rock Raspy Supraglottic False-Fold Drive Vocal Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(0.52, VocalRegisterStyle::ContemporaryBelt), FamilyAcousticEquation, "Borch et al. (2004, J. Voice Distorted Rock Singing Acoustics)", (110.0, 659.25), &[680.0, 1620.0, 3100.0], HARMONIC_1_TO_8, 3100.0, 0.52, 15.0, (0.0, 20.0), 10.0, "Ventricular fold period-doubling modulation over high-closure Rd=0.52 carrier without digital clipping"),
    prior!("tuvan_sygyt_overtone_throat_singer", "Tuvan Sygyt / Khoomei High-Q Overtone Vocal Benchmark", HumanVocalArchetypes, GlottalSourceFilterLf(0.50, VocalRegisterStyle::ContemporaryBelt), MeasuredSpecimen, "Levin & Edgerton (1999, Sci. Am.); Kob (2004, Overtone Singing)", (65.41, 220.0), &[145.0, 1760.0, 2420.0], HARMONIC_1_TO_8, 2200.0, 0.5, 14.0, (0.0, 17.0), 5.0, "Aryepiglottic constriction sharpening F2 above Q=25 to isolate single flute-like harmonics m=6..12"),
];

#[cfg(test)]
mod tests {
    use crate::book_priors::*;

    #[test]
    fn unified_catalog_has_204_unique_entries_across_nine_families() {
        assert_eq!(all_book_priors().len(), 204);
        let families = [
            InstrumentFamily::GrandAndUprightPianos,
            InstrumentFamily::ElectromechanicalAndPipeKeys,
            InstrumentFamily::BowedStrings,
            InstrumentFamily::AcousticAndWorldPluckedStrings,
            InstrumentFamily::ElectricGuitarsAndBasses,
            InstrumentFamily::WoodwindsAndFreeReeds,
            InstrumentFamily::BrassInstruments,
            InstrumentFamily::TunedAndAcousticPercussion,
            InstrumentFamily::HumanVocalArchetypes,
        ];
        let mut sum = 0_usize;
        for fam in families {
            let bucket = book_priors_by_family(fam);
            assert!(bucket.len() >= 18);
            sum += bucket.len();
        }
        assert_eq!(sum, 204);

        for (i, entry) in all_book_priors().iter().enumerate() {
            assert!(entry.f0_range_hz.0 > 10.0);
            assert!(entry.f0_range_hz.1 > entry.f0_range_hz.0);
            assert!(entry.characteristic_cutoff_or_peak_hz >= 350.0);
            assert!(entry.pitch_or_tuning_tolerance_cents > 0.0);
            assert!(!entry.modal_or_formant_hz.is_empty());
            assert!(!entry.overtone_ratios.is_empty());
            for later in all_book_priors().iter().skip(i + 1) {
                assert_ne!(entry.id, later.id);
            }
        }
    }

    #[test]
    fn unified_solvers_and_legacy_bridge_couple_cleanly_to_catalog_204() {
        let fazioli =
            PianoScaleParameters::for_model(PianoModelPreset::FazioliF308FourPedalConcert);
        let steinway_b = PianoScaleParameters::for_model(PianoModelPreset::SteinwayModelB211Uiowa);
        let spinet = PianoScaleParameters::for_model(PianoModelPreset::FeltRailMutedSpinetUpright);
        let bluethner =
            PianoScaleParameters::for_model(PianoModelPreset::BluethnerModel1Aliquot280);
        assert!(fazioli.predicted_inharmonicity_b(36) < steinway_b.predicted_inharmonicity_b(36));
        assert!(steinway_b.predicted_inharmonicity_b(36) < spinet.predicted_inharmonicity_b(36));
        assert_eq!(bluethner.total_strings_for_key(72), 4);

        let noisy_e4 = [
            (1, 331.70, 0.0),
            (2, 660.45, -5.0),
            (3, 990.80, -6.2),
            (4, 1321.50, -8.1),
            (5, 1652.80, -18.0),
        ];
        let (f0_e4, cents_e4, b_e4) =
            estimate_book_guided_piano_f0_and_b(64, &steinway_b, &noisy_e4);
        assert!((-6.0..=4.5).contains(&cents_e4));
        assert!((f0_e4 - 330.0).abs() < 1.5);
        assert!((0.000_25..=0.000_90).contains(&b_e4));

        let c4_note = lookup_piano_note_for_model(60, PianoModelPreset::SteinwayModelD274);
        let mut dry_buf = vec![0.0_f64; 11025];
        render_piano_dry_strings(&c4_note, &steinway_b, 0.85, 0.15, 44100.0, &mut dry_buf);
        assert!(dry_buf.last().copied().unwrap_or(1.0).abs() < 1e-6);

        let v_bounds = VocalBookBounds::default();
        let v_obs = VocalFrameObservation {
            f0_hz: 587.33,
            neutral_f1_hz: 500.0,
            estimated_spl_db: 90.0,
            measured_tilt_db_per_oct: -8.0,
            singers_band_rel_db: -7.5,
            vibrato_rate_hz: Some(12.0),
            vibrato_extent_cents: Some(240.0),
        };
        let v_state = estimate_book_guided_vocal_state(
            &v_bounds,
            VocalRegisterStyle::ContemporaryBelt,
            0.55,
            &v_obs,
        );
        assert!(v_state.target_f1_hz > 1000.0);
        assert!((5.2..=6.8).contains(&v_state.vibrato_rate_hz));

        if let Some(soprano) = lookup_book_prior("coloratura_queen_of_night_soprano") {
            let v_targets = compute_rebody_vector_targets(soprano, 880.0, 0.85);
            assert!(v_targets.warmth_foundation_hz >= 880.0);
        } else {
            panic!("missing coloratura_queen_of_night_soprano");
        }

        if let Some(tabla) = bridge_legacy_studio_source("tabla") {
            assert_eq!(tabla.id, "delhi_syahi_harmonic_dayan_tabla");
            assert_eq!(
                predict_partial_frequencies_hz(tabla, 200.0),
                vec![200.0, 400.0, 600.0, 800.0, 1000.0]
            );
        } else {
            panic!("legacy bridge failed on tabla");
        }
        assert!(bridge_legacy_studio_source("unknown_source").is_none());
        assert_eq!(
            bridge_legacy_studio_source("keyboards_&_free_reed_electric_piano__rhodes___tine_amp_")
                .map(|p| p.id),
            Some("fender_rhodes_mark_i_stage_73")
        );
        assert_eq!(
            bridge_legacy_studio_source("keyboards_&_free_reed_electric_piano__wurlitzer_reed_")
                .map(|p| p.id),
            Some("wurlitzer_200a_reed_ep")
        );
        assert_eq!(
            bridge_legacy_studio_source("winds___woodwinds_english_horn__cor_anglais_")
                .map(|p| p.id),
            Some("loree_pear_bulb_english_horn")
        );
        assert_eq!(
            bridge_legacy_studio_source("winds___woodwinds_bass_clarinet").map(|p| p.id),
            Some("buffet_prestige_low_c_bass_clarinet")
        );
        assert_eq!(
            bridge_legacy_studio_source("winds___woodwinds_alto_saxophone").map(|p| p.id),
            Some("selmer_mark_vi_alto_saxophone")
        );
        assert_eq!(
            bridge_legacy_studio_source("strings___plucked_&_fretted_concert_pedal_harp")
                .map(|p| p.id),
            Some("lyon_healy_style23_concert_pedal_harp")
        );
        assert_eq!(
            bridge_legacy_studio_source("hofner_violin_bass").map(|p| p.id),
            Some("hofner_500_1_hollow_violin_bass")
        );
        assert_eq!(
            bridge_legacy_studio_source("yamaha_electric_grand").map(|p| p.id),
            Some("yamaha_cp80_electric_grand")
        );

        let nan_piano = [
            (1, 330.0, f64::NAN),
            (2, 660.0, -5.0),
            (3, 990.0, -6.0),
            (4, 1320.0, -7.0),
        ];
        let (f0_nan, c_nan, b_nan) =
            estimate_book_guided_piano_f0_and_b(64, &steinway_b, &nan_piano);
        assert!(f0_nan.is_finite() && c_nan.is_finite() && b_nan.is_finite());

        let mut zero_sr_buf = [1.0_f64; 16];
        render_piano_dry_strings(&c4_note, &steinway_b, f64::NAN, 0.1, 0.0, &mut zero_sr_buf);
        assert!(zero_sr_buf.iter().all(|&s| s == 0.0));

        let nan_vocal_obs = VocalFrameObservation {
            f0_hz: f64::NAN,
            neutral_f1_hz: f64::NAN,
            estimated_spl_db: f64::NAN,
            measured_tilt_db_per_oct: f64::NAN,
            singers_band_rel_db: f64::NAN,
            vibrato_rate_hz: Some(f64::NAN),
            vibrato_extent_cents: Some(f64::NAN),
        };
        let nan_vs = estimate_book_guided_vocal_state(
            &v_bounds,
            VocalRegisterStyle::StudioModal,
            f64::NAN,
            &nan_vocal_obs,
        );
        assert!(
            nan_vs.f0_hz.is_finite()
                && nan_vs.lf_rd.is_finite()
                && nan_vs.target_f1_hz.is_finite()
                && nan_vs.singers_formant_target_db.is_finite()
        );
        if let Some(piano) = lookup_book_prior("steinway_model_b_211_uiowa") {
            let t = compute_rebody_vector_targets(piano, f64::NAN, f64::NAN);
            assert!(
                t.warmth_foundation_hz.is_finite() && t.dynamic_upper_tilt_boost_db.is_finite()
            );
        }
        assert!(electric_pickup_rlc_response_db(3200.0, 3200.0, f64::NAN).is_finite());
        assert!(electric_pickup_rlc_response_db(3200.0, 3200.0, 1.6) > 3.5);
        assert!((topfer_organ_pipe_diameter_ratio(f64::NAN) - 1.0).abs() < 1e-12);
        assert!((topfer_organ_pipe_diameter_ratio(16.0) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn all_204_priors_satisfy_monotonic_frequency_and_decay_invariants() {
        for prior in all_book_priors() {
            assert!(
                prior.f0_range_hz.0.is_finite()
                    && prior.f0_range_hz.1.is_finite()
                    && 0.0 < prior.f0_range_hz.0
                    && prior.f0_range_hz.0 < prior.f0_range_hz.1,
                "invalid f0_range_hz on {}",
                prior.id
            );
            assert!(
                !prior.overtone_ratios.is_empty(),
                "empty overtone_ratios on {}",
                prior.id
            );
            for (idx, &r) in prior.overtone_ratios.iter().enumerate() {
                assert!(
                    r.is_finite() && r > 0.0,
                    "non-positive overtone ratio on {}",
                    prior.id
                );
                if idx > 0 {
                    assert!(
                        r > prior.overtone_ratios[idx - 1],
                        "non-ascending overtone_ratios on {}",
                        prior.id
                    );
                }
            }
            assert!(
                !prior.modal_or_formant_hz.is_empty(),
                "empty modal_or_formant_hz on {}",
                prior.id
            );
            for (idx, &m) in prior.modal_or_formant_hz.iter().enumerate() {
                assert!(
                    m.is_finite() && m > 0.0,
                    "non-positive modal_or_formant_hz on {}",
                    prior.id
                );
                if idx > 0 {
                    assert!(
                        m > prior.modal_or_formant_hz[idx - 1],
                        "non-ascending modal_or_formant_hz on {}",
                        prior.id
                    );
                }
            }
            let (df, ds) = prior.decay_fast_slow_db_per_s;
            assert!(
                df.is_finite() && ds.is_finite() && ds > 0.0 && (df == 0.0 || df >= ds),
                "invalid decay_fast_slow_db_per_s ({df}, {ds}) on {}",
                prior.id
            );
            assert!(
                prior.characteristic_cutoff_or_peak_hz.is_finite()
                    && prior.characteristic_cutoff_or_peak_hz > 0.0
                    && prior.loaded_q_or_brassiness.is_finite()
                    && prior.loaded_q_or_brassiness > 0.0
                    && prior.dynamic_bloom_db_per_oct.is_finite()
                    && prior.pitch_or_tuning_tolerance_cents.is_finite()
                    && prior.pitch_or_tuning_tolerance_cents > 0.0,
                "invalid scalar invariants on {}",
                prior.id
            );
        }
    }

    #[test]
    fn all_138_legacy_studio_catalog_sources_bridge_accurately_without_collisions() {
        let sources = crate::studio_catalog::source_catalog();
        assert_eq!(sources.len(), 138);

        let mut neutral_indices = Vec::new();
        for (idx, src) in sources.iter().enumerate() {
            let rig = crate::studio_catalog::StudioRig {
                source_index: idx,
                ..crate::studio_catalog::StudioRig::default()
            };
            let resolved = resolve_stage1_prior_for_rig(None, &rig, &sources);
            match resolved {
                None => neutral_indices.push(idx),
                Some(prior) => {
                    // Verify specific notorious collision cases stay in their true physical families.
                    if src.id.contains("piano_accordion") {
                        assert_eq!(prior.id, "concert_free_reed_accordion");
                    } else if src.id.contains("flugelhorn") {
                        assert_eq!(prior.id, "couesnon_monopole_conical_flugelhorn");
                    } else if src.id.contains("baritone_horn") {
                        assert_eq!(prior.id, "besson_sovereign_be967_euphonium");
                    } else if src.id.contains("countertenor") {
                        assert_eq!(prior.id, "baroque_falsetto_countertenor");
                    } else if src.id.contains("mezzo_soprano") {
                        assert_eq!(prior.id, "operatic_warm_mezzo_soprano");
                    } else if src.id.contains("coloratura") {
                        assert_eq!(prior.id, "coloratura_queen_of_night_soprano");
                    } else if src.id.contains("guitar_combo") || src.id.contains("guitar_cab") {
                        assert_eq!(prior.family, InstrumentFamily::ElectricGuitarsAndBasses);
                    } else if src.id.contains("bass_combo") || src.id.contains("bass_cabinet") {
                        assert_eq!(prior.family, InstrumentFamily::ElectricGuitarsAndBasses);
                    } else if src.id.contains("viola_da_gamba") {
                        assert_eq!(prior.id, "seven_string_bass_viola_da_gamba");
                    } else if src.id.contains("pan_flute") {
                        assert_eq!(prior.id, "andean_closed_bamboo_siku_panpipe");
                    } else if src.id.contains("vibraphone") {
                        assert_eq!(prior.id, "motorized_aluminum_jazz_vibraphone");
                    } else if src.id.contains("tubular_bells") {
                        assert_eq!(prior.id, "deagan_orchestral_brass_tubular_chimes");
                    } else if src.id.contains("celesta") {
                        assert_eq!(prior.id, "mustel_concert_celesta");
                    }
                }
            }
        }
        // Exactly index 0 (Unknown), index 77 (Full Overhead Drum Kit), and indices 133..=137
        // (multi-performer vocal/string/combo ensembles) remain neutral (`None`); all 131 solo
        // instruments, amps, and vocal profiles bridge cleanly onto CATALOG_204.
        assert_eq!(neutral_indices, vec![0, 77, 133, 134, 135, 136, 137]);
    }

    #[test]
    fn public_solvers_resist_plus_minus_infinity_nan_zero_and_negative_inputs() {
        let bad_vals = [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            0.0,
            -1.0,
            -1.0e9,
            1.0e9,
        ];
        let v_bounds = VocalBookBounds::default();
        let steinway_b = PianoScaleParameters::default();
        let c4_note = lookup_piano_note_for_model(60, PianoModelPreset::SteinwayModelB211Uiowa);

        for prior in all_book_priors().iter().step_by(17) {
            for &bad in &bad_vals {
                let partials = predict_partial_frequencies_hz(prior, bad);
                assert!(!partials.is_empty());
                assert!(
                    partials.iter().all(|f| f.is_finite() && *f > 0.0),
                    "non-finite partial on {} for f0={bad}",
                    prior.id
                );
                let targets = compute_rebody_vector_targets(prior, bad, bad);
                assert!(
                    targets.expected_partials_hz.iter().all(|f| f.is_finite())
                        && targets.warmth_foundation_hz.is_finite()
                        && targets.presence_bridge_hill_hz.is_finite()
                        && targets.dynamic_upper_tilt_boost_db.is_finite()
                        && targets.capture_tail_decay_db_per_s.is_finite()
                );
            }
        }

        for &a in &bad_vals {
            assert!(flattop_window_weight(usize::MAX, 64).is_finite());
            assert!(v_bounds.lf_return_phase_ra(a).is_finite());
            assert!(v_bounds.lf_spectral_tilt_db_per_oct(a).is_finite());
            assert!(topfer_organ_pipe_diameter_ratio(a).is_finite());
            assert!(topfer_organ_pipe_diameter_ratio(a) > 0.0);
            for &b in &bad_vals {
                assert!(v_bounds.lf_return_corner_hz(a, b).is_finite());
                assert!(v_bounds
                    .target_f1_resonance_hz(VocalRegisterStyle::ClassicalSoprano, a, b)
                    .is_finite());
                assert!(electric_pickup_rlc_response_db(a, b, a).is_finite());
            }
            let extreme_obs = [
                (1, a, a),
                (2, 660.0, 1.0e300),
                (3, 990.0, -5.0),
                (4, 1320.0, -6.0),
                (5, 1650.0, -7.0),
            ];
            let (f0_e, c_e, b_e) =
                estimate_book_guided_piano_f0_and_b(64, &steinway_b, &extreme_obs);
            assert!(f0_e.is_finite() && c_e.is_finite() && b_e.is_finite());

            let mut dry_buf = [0.0_f64; 64];
            render_piano_dry_strings(&c4_note, &steinway_b, a, a, 48_000.0, &mut dry_buf);
            assert!(dry_buf.iter().all(|s| s.is_finite()));
        }
    }
}
