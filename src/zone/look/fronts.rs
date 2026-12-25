//! The fronts of the neighbourhood look: where each is on the sheets, what it measures and
//! what it is for. (Made with the sheets, from the photographs; not written by hand.)

use super::{Front, Role::*};

/// The sheets' sides in texels.
pub const SIDE: [f32; 2] = [4096.0, 2048.0];
/// How many photographs the fronts are from.
pub const PHOTOS: usize = 26;

#[rustfmt::skip]
pub const FRONTS: [Front; 59] = [
    Front { name: "oficinas", sheet: 0, at: [8, 8, 885, 1035], w: 8.85, h: 10.35, role: Offices, gate: None, text: false, photo: 0 },
    Front { name: "fabrica_roja", sheet: 0, at: [909, 8, 1560, 770], w: 15.60, h: 7.70, role: Works, gate: Some((4.9, 1.6)), text: false, photo: 1 },
    Front { name: "casa_boedo", sheet: 0, at: [2485, 8, 535, 640], w: 5.35, h: 6.40, role: House, gate: None, text: false, photo: 2 },
    Front { name: "casa_chalet", sheet: 0, at: [3036, 8, 745, 638], w: 7.45, h: 6.38, role: House, gate: Some((5.88, 2.5)), text: false, photo: 3 },
    Front { name: "negocio_cantina", sheet: 0, at: [3036, 662, 590, 380], w: 5.90, h: 3.80, role: Shop, gate: None, text: true, photo: 4 },
    Front { name: "fabrica_porton", sheet: 0, at: [8, 1059, 1772, 689], w: 18.65, h: 7.25, role: Works, gate: Some((11.35, 5.3)), text: false, photo: 5 },
    Front { name: "casa_bruselas", sheet: 0, at: [1796, 1059, 600, 615], w: 6.00, h: 6.15, role: House, gate: None, text: false, photo: 6 },
    Front { name: "casa_bruselas2", sheet: 0, at: [2412, 1059, 600, 615], w: 6.00, h: 6.15, role: House, gate: None, text: false, photo: 6 },
    Front { name: "fabrica_darsena", sheet: 0, at: [3028, 1059, 980, 610], w: 9.80, h: 6.10, role: Works, gate: Some((7.0, 5.4)), text: true, photo: 7 },
    Front { name: "casa_boedo2", sheet: 0, at: [8, 1764, 295, 560], w: 2.95, h: 5.60, role: House, gate: None, text: false, photo: 2 },
    Front { name: "fabrica_chapa", sheet: 0, at: [319, 1764, 1300, 520], w: 13.00, h: 5.20, role: Works, gate: Some((2.3, 4.4)), text: false, photo: 8 },
    Front { name: "negocio_panaderia", sheet: 0, at: [1635, 1764, 870, 485], w: 8.70, h: 4.85, role: Shop, gate: None, text: true, photo: 9 },
    Front { name: "torre_piso", sheet: 0, at: [2521, 1764, 412, 455], w: 5.15, h: 5.69, role: Storeys, gate: None, text: false, photo: 10 },
    Front { name: "negocio_esquina", sheet: 0, at: [2949, 1764, 515, 422], w: 5.15, h: 4.22, role: Shop, gate: None, text: true, photo: 11 },
    Front { name: "casa_ciudadela", sheet: 0, at: [8, 2340, 900, 420], w: 9.00, h: 4.20, role: House, gate: Some((7.75, 2.45)), text: false, photo: 12 },
    Front { name: "casa_camarones", sheet: 0, at: [924, 2340, 680, 420], w: 6.80, h: 4.20, role: House, gate: None, text: false, photo: 13 },
    Front { name: "casa_ciudadela2", sheet: 0, at: [1620, 2340, 900, 420], w: 9.00, h: 4.20, role: House, gate: Some((7.75, 2.45)), text: false, photo: 12 },
    Front { name: "negocio_confiteria", sheet: 0, at: [2536, 2340, 750, 418], w: 7.50, h: 4.18, role: Shop, gate: None, text: true, photo: 14 },
    Front { name: "negocio_taller", sheet: 0, at: [3302, 2340, 683, 388], w: 6.83, h: 3.88, role: Shop, gate: None, text: true, photo: 15 },
    Front { name: "casa_crema", sheet: 0, at: [8, 2776, 680, 360], w: 6.80, h: 3.60, role: House, gate: Some((4.6, 2.15)), text: false, photo: 16 },
    Front { name: "casa_crema2", sheet: 0, at: [704, 2776, 680, 360], w: 6.80, h: 3.60, role: House, gate: Some((4.6, 2.15)), text: false, photo: 16 },
    Front { name: "casa_muro", sheet: 0, at: [1400, 2776, 630, 335], w: 6.30, h: 3.35, role: House, gate: None, text: false, photo: 17 },
    Front { name: "casa_piedra", sheet: 0, at: [2046, 2776, 830, 320], w: 8.30, h: 3.20, role: House, gate: None, text: false, photo: 18 },
    Front { name: "casa_moderna", sheet: 0, at: [8, 3152, 860, 310], w: 8.60, h: 3.10, role: House, gate: Some((6.15, 3.6)), text: false, photo: 19 },
    Front { name: "piso_bruselas", sheet: 0, at: [884, 3152, 600, 300], w: 6.00, h: 3.00, role: Upper, gate: None, text: false, photo: 6 },
    Front { name: "depto_pb", sheet: 0, at: [1500, 3152, 650, 295], w: 6.50, h: 2.95, role: Entrance, gate: None, text: false, photo: 20 },
    Front { name: "depto_piso", sheet: 0, at: [2166, 3152, 660, 290], w: 6.60, h: 2.90, role: Storey, gate: None, text: false, photo: 20 },
    Front { name: "casa_ladrillo", sheet: 1, at: [8, 8, 640, 620], w: 6.40, h: 6.20, role: House, gate: None, text: false, photo: 21 },
    Front { name: "casa_duplex", sheet: 1, at: [664, 8, 710, 550], w: 7.10, h: 5.50, role: House, gate: None, text: false, photo: 22 },
    Front { name: "casa_sarmiento", sheet: 1, at: [1390, 8, 595, 398], w: 5.95, h: 3.98, role: House, gate: None, text: false, photo: 23 },
    Front { name: "casa_duplex2", sheet: 1, at: [8, 644, 710, 550], w: 7.10, h: 5.50, role: House, gate: None, text: false, photo: 22 },
    Front { name: "casa_duplex3", sheet: 1, at: [734, 644, 710, 550], w: 7.10, h: 5.50, role: House, gate: None, text: false, photo: 22 },
    Front { name: "negocio_azul", sheet: 1, at: [8, 1210, 675, 406], w: 6.75, h: 4.06, role: Shop, gate: None, text: false, photo: 24 },
    Front { name: "negocio_pasteleria", sheet: 1, at: [699, 1210, 840, 358], w: 8.40, h: 3.58, role: Shop, gate: None, text: true, photo: 25 },
    Front { name: "piso_duplex", sheet: 1, at: [840, 1632, 560, 280], w: 5.60, h: 2.80, role: Upper, gate: None, text: false, photo: 22 },
    Front { name: "ciudadela_a", sheet: 0, at: [8, 2340, 565, 420], w: 5.65, h: 4.20, role: House, gate: None, text: false, photo: 12 },
    Front { name: "ciudadela_b", sheet: 0, at: [563, 2340, 345, 420], w: 3.45, h: 4.20, role: House, gate: Some((2.2, 2.45)), text: false, photo: 12 },
    Front { name: "piedra_a", sheet: 0, at: [2046, 2776, 435, 320], w: 4.35, h: 3.20, role: House, gate: None, text: false, photo: 18 },
    Front { name: "crema_b", sheet: 0, at: [268, 2776, 418, 360], w: 4.18, h: 3.60, role: House, gate: Some((2.0, 2.15)), text: false, photo: 16 },
    Front { name: "moderna_a", sheet: 0, at: [8, 3152, 440, 310], w: 4.40, h: 3.10, role: House, gate: None, text: false, photo: 19 },
    Front { name: "moderna_b", sheet: 0, at: [443, 3152, 423, 310], w: 4.23, h: 3.10, role: House, gate: Some((1.8, 3.6)), text: false, photo: 19 },
    Front { name: "camarones_a", sheet: 0, at: [924, 2340, 380, 420], w: 3.80, h: 4.20, role: House, gate: None, text: false, photo: 13 },
    Front { name: "sarmiento_a", sheet: 1, at: [1390, 8, 320, 398], w: 3.20, h: 3.98, role: House, gate: None, text: false, photo: 23 },
    Front { name: "taller_a", sheet: 0, at: [3477, 2340, 505, 388], w: 5.05, h: 3.88, role: Shop, gate: None, text: true, photo: 15 },
    Front { name: "confiteria_a", sheet: 0, at: [2536, 2340, 490, 418], w: 4.90, h: 4.18, role: Shop, gate: None, text: true, photo: 14 },
    Front { name: "confiteria_b", sheet: 0, at: [3021, 2340, 265, 418], w: 2.65, h: 4.18, role: Shop, gate: None, text: true, photo: 14 },
    Front { name: "panaderia_a", sheet: 0, at: [1635, 1764, 415, 485], w: 4.15, h: 4.85, role: Shop, gate: None, text: true, photo: 9 },
    Front { name: "azul_a", sheet: 1, at: [318, 1210, 365, 406], w: 3.65, h: 4.06, role: Shop, gate: None, text: false, photo: 24 },
    Front { name: "pasteleria_a", sheet: 1, at: [837, 1210, 702, 358], w: 7.02, h: 3.58, role: Shop, gate: None, text: true, photo: 25 },
    Front { name: "chapa_a", sheet: 0, at: [319, 1764, 462, 520], w: 4.62, h: 5.20, role: Works, gate: Some((2.3, 4.4)), text: false, photo: 8 },
    Front { name: "chapa_b", sheet: 0, at: [779, 1764, 835, 520], w: 8.35, h: 5.20, role: Works, gate: None, text: false, photo: 8 },
    Front { name: "roja_a", sheet: 0, at: [1169, 8, 1115, 770], w: 11.15, h: 7.70, role: Works, gate: Some((2.3, 1.6)), text: false, photo: 1 },
    Front { name: "porton_a", sheet: 0, at: [569, 1059, 838, 689], w: 8.82, h: 7.25, role: Works, gate: Some((5.45, 5.3)), text: false, photo: 5 },
    Front { name: "porton_b", sheet: 0, at: [8, 1059, 798, 689], w: 8.40, h: 7.25, role: Works, gate: None, text: false, photo: 5 },
    Front { name: "ciudadela_a2", sheet: 0, at: [1620, 2340, 565, 420], w: 5.65, h: 4.20, role: House, gate: None, text: false, photo: 12 },
    Front { name: "ciudadela_b2", sheet: 0, at: [2175, 2340, 345, 420], w: 3.45, h: 4.20, role: House, gate: Some((2.2, 2.45)), text: false, photo: 12 },
    Front { name: "crema_b2", sheet: 0, at: [964, 2776, 418, 360], w: 4.18, h: 3.60, role: House, gate: Some((2.0, 2.15)), text: false, photo: 16 },
    Front { name: "fondo", sheet: 0, at: [894, 3257, 218, 145], w: 2.18, h: 1.45, role: Rear, gate: None, text: false, photo: 6 },
    Front { name: "fondo_b", sheet: 1, at: [934, 1674, 148, 121], w: 1.48, h: 1.21, role: Rear, gate: None, text: false, photo: 22 },
];

/// The blind walls and the roofs, on each of the sheets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blank {
    Grey,
    Brick,
    White,
    Sheet,
    Membrane,
    Terrace,
    Screed,
    Tank,
    Zinc,
}

#[rustfmt::skip]
pub const BLANKS: [[[u32; 4]; 9]; 2] = [
    [[2485, 664, 400, 320], [3480, 1764, 400, 320], [2892, 2776, 400, 320], [3308, 2776, 400, 320], [3797, 8, 252, 252], [3797, 276, 252, 252], [3797, 544, 252, 252], [3724, 2776, 252, 252], [2842, 3152, 252, 252]],
    [[1460, 644, 400, 320], [1555, 1210, 400, 320], [8, 1632, 400, 320], [424, 1632, 400, 320], [1390, 422, 126, 126], [1460, 980, 126, 126], [1876, 644, 126, 126], [1876, 786, 126, 126], [1876, 928, 126, 126]],
];
