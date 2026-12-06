mod alpine_dawn;
mod amer_fort;
mod aurora_fjord;
mod black_prism;
mod cloud_sea;
mod command_city;
mod common;
mod deep_reef;
mod desert_night;
mod earthrise;
mod gangaur_ghat;

use alpine_dawn::AlpineDawn;
use amer_fort::AmerFort;
use aurora_fjord::AuroraFjord;
use black_prism::BlackPrism;
use cloud_sea::CloudSea;
use command_city::CommandCity;
use common::{GLYPHS, H, N, W};
use deep_reef::DeepReef;
use desert_night::DesertNight;
use earthrise::Earthrise;
use gangaur_ghat::GangaurGhat;

enum ActiveScene {
    AlpineDawn(AlpineDawn),
    AmerFort(AmerFort),
    AuroraFjord(AuroraFjord),
    BlackPrism(BlackPrism),
    CloudSea(CloudSea),
    CommandCity(CommandCity),
    DeepReef(DeepReef),
    DesertNight(DesertNight),
    Earthrise(Earthrise),
    GangaurGhat(GangaurGhat),
}

impl ActiveScene {
    fn from_id(id: u32) -> Self {
        match id {
            0 => Self::AlpineDawn(AlpineDawn::new()),
            1 => Self::AmerFort(AmerFort::new()),
            2 => Self::AuroraFjord(AuroraFjord::new()),
            3 => Self::BlackPrism(BlackPrism::new()),
            4 => Self::CloudSea(CloudSea::new()),
            5 => Self::CommandCity(CommandCity::new()),
            6 => Self::DeepReef(DeepReef::new()),
            7 => Self::DesertNight(DesertNight::new()),
            8 => Self::Earthrise(Earthrise::new()),
            _ => Self::GangaurGhat(GangaurGhat::new()),
        }
    }

    fn render(&mut self, t: f32, cells: &mut [u8]) {
        match self {
            Self::AlpineDawn(s) => s.render(t, cells),
            Self::AmerFort(s) => s.render(t, cells),
            Self::AuroraFjord(s) => s.render(t, cells),
            Self::BlackPrism(s) => s.render(t, cells),
            Self::CloudSea(s) => s.render(t, cells),
            Self::CommandCity(s) => s.render(t, cells),
            Self::DeepReef(s) => s.render(t, cells),
            Self::DesertNight(s) => s.render(t, cells),
            Self::Earthrise(s) => s.render(t, cells),
            Self::GangaurGhat(s) => s.render(t, cells),
        }
    }
}

struct State {
    cells: [u8; N * 4],
    scene_id: u32,
    scene: ActiveScene,
}

static mut STATE: Option<State> = None;

#[allow(static_mut_refs)]
fn get_state() -> &'static mut State {
    unsafe {
        if STATE.is_none() {
            STATE = Some(State {
                cells: [255; N * 4],
                scene_id: 0,
                scene: ActiveScene::from_id(0),
            });
        }
        STATE.as_mut().unwrap()
    }
}

#[no_mangle]
pub extern "C" fn select_scene(id: u32) {
    let clamped = id.min(9);
    let st = get_state();
    if st.scene_id != clamped {
        st.scene_id = clamped;
        st.scene = ActiveScene::from_id(clamped);
    }
}

#[no_mangle]
pub extern "C" fn render(t: f32) {
    let st = get_state();
    let State { cells, scene, .. } = st;
    scene.render(t, cells);
}

#[no_mangle]
pub extern "C" fn get_cell_ptr() -> *const u8 {
    get_state().cells.as_ptr()
}

#[no_mangle]
pub extern "C" fn get_cols() -> u32 {
    W as u32
}

#[no_mangle]
pub extern "C" fn get_rows() -> u32 {
    H as u32
}

#[no_mangle]
pub extern "C" fn get_cell_aspect() -> f32 {
    1.0
}

#[no_mangle]
pub extern "C" fn get_fps() -> u32 {
    15
}

#[no_mangle]
pub extern "C" fn get_glyphs_ptr() -> *const u32 {
    GLYPHS.as_ptr()
}

#[no_mangle]
pub extern "C" fn get_glyphs_len() -> u32 {
    GLYPHS.len() as u32
}
