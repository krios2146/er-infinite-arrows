use eldenring::{
    cs::{CSTaskGroupIndex, CSTaskImp, WorldChrMan, WorldChrManDbgFlags},
    fd4::FD4TaskData,
    util::system::wait_for_system_init,
};
use fromsoftware_shared::{program::Program, task::*, FromStatic};
use pelite::{
    pattern,
    pe32::headers::SectionHeader,
    pe64::{Pe, PeObject, PeView},
};
use std::{
    ptr::read_unaligned,
    time::Duration,
};

const CHR_DBG_FLAGS_PATTERN_STR: &str = "80 3D ? ? ? ? 00 0F 85 ? ? ? ? 32 C0 48";

const OFFSET: usize = 2;
const ADDITIONAL: usize = 7;

fn get_pe_view() -> PeView<'static> {
    let pe_view = match Program::current() {
        Program::Mapping(mapping) => mapping,
        Program::File(file) => PeView::from_bytes(file.image()).unwrap()
    };

    pe_view
}

fn get_text_header(pe: PeView<'_>) -> &SectionHeader {
    let text_header = match pe
        .section_headers()
        .iter()
        .find(|h| h.name() == Ok(".text"))
    {
        Some(h) => h,
        None => panic!()
    };
    text_header
}

fn find_chr_dbg_flags_ptr_rva(pe_view: PeView) -> usize {
    let pattern = match pattern::parse(CHR_DBG_FLAGS_PATTERN_STR) {
        Ok(p) => p,
        Err(_) => panic!()
    };

    let text_header = get_text_header(pe_view);
    let scanner = pe_view.scanner();

    let mut matched_rva = [0; 8];
    let mut matches = scanner.matches(&*pattern, text_header.file_range());

    if !matches.next(&mut matched_rva) {
        panic!()
    }

    let chr_dbg_flags_ptr_rva = matched_rva[0] as usize;


    chr_dbg_flags_ptr_rva
}

fn get_chr_dbg_ptr(base: *const u8, chr_dbg_flags_ptr_rva: usize) -> *const u64 {
    unsafe {
        let chr_dbg_ptr_va: *const u8 = base.add(chr_dbg_flags_ptr_rva);

        // readInteger(addr + entry.offset)
        let offset_value: u32 = read_unaligned(chr_dbg_ptr_va.add(OFFSET) as *const u32);

        // addr + readInteger(addr + entry.offset) + entry.additional
        let chr_dbg_ptr_va: *const u64 = chr_dbg_ptr_va.add(offset_value as usize).add(ADDITIONAL) as *const u64;

        chr_dbg_ptr_va
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn DllMain(_hmodule: u64, reason: u32) -> bool {
    if reason != 1 {
        return true;
    }

    std::thread::spawn(|| {
        wait_for_system_init(&Program::current(), Duration::MAX)
            .expect("Timeout waiting for system init");

        let cs_task = unsafe { CSTaskImp::instance().unwrap() };
        let mut arrows_modded: bool = false;

        cs_task.run_recurring(
            move |_: &FD4TaskData| {
                let Some(main_player) = unsafe { WorldChrMan::instance() }
                    .ok()
                    .and_then(|world_chr_man| world_chr_man.main_player.as_mut())
                else {
                    return
                };
                if arrows_modded || main_player.chr_ins.module_container.data.hp < 0 {
                    return;
                }

                let pe_view = get_pe_view();
                let chr_dbg_flags_ptr_rva = find_chr_dbg_flags_ptr_rva(pe_view);
                let chr_dbg_flags_ptr: *mut WorldChrManDbgFlags = get_chr_dbg_ptr(pe_view.image().as_ptr(), chr_dbg_flags_ptr_rva) as *mut WorldChrManDbgFlags;
                let chr_dbg_flags: &mut WorldChrManDbgFlags = unsafe { &mut *chr_dbg_flags_ptr };

                chr_dbg_flags.all_no_arrow_consume = true;

                arrows_modded = true;
            },
            CSTaskGroupIndex::FrameBegin,
        );
    });
    true
}