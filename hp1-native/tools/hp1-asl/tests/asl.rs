use hp1_asl::decoder::Insn;
use hp1_asl::disasm::disassemble;
use hp1_asl::error::Error;
use hp1_asl::table::OpcodeTable;
use hp1_asl::vm::{Flow, Handler, Interpreter, Trigger, Vm};
use proptest::prelude::*;

fn sample_table() -> OpcodeTable {
    OpcodeTable::parse_tsv(
        "opcode\textra_words\thandler_address\tname\tstatus\n\
         0x000\t0\t0x100\tempty\timplemented\n\
         0x002\t1\t0x200\tskip_encoded_records\tdocumented\n\
         0x005\t0\t0x300\tpush_script_word\timplemented\n",
    )
    .unwrap()
}

struct SetReg(usize);
impl Handler for SetReg {
    fn execute(&mut self, vm: &mut Vm, insn: &Insn) -> hp1_asl::Result<Flow> {
        vm.regs[self.0] = insn.imm as i32;
        Ok(Flow::Next)
    }
}

struct JumpAbs;
impl Handler for JumpAbs {
    fn execute(&mut self, _vm: &mut Vm, insn: &Insn) -> hp1_asl::Result<Flow> {
        Ok(Flow::Jump(insn.imm as usize))
    }
}

struct Halt;
impl Handler for Halt {
    fn execute(&mut self, _vm: &mut Vm, _insn: &Insn) -> hp1_asl::Result<Flow> {
        Ok(Flow::Halt)
    }
}

struct Nop;
impl Handler for Nop {
    fn execute(&mut self, _vm: &mut Vm, _insn: &Insn) -> hp1_asl::Result<Flow> {
        Ok(Flow::Next)
    }
}

struct RegisterTrigger;
impl Handler for RegisterTrigger {
    fn execute(&mut self, vm: &mut Vm, insn: &Insn) -> hp1_asl::Result<Flow> {
        vm.triggers.push(Trigger {
            kind: 4,
            raw: insn.imm as u32,
            continuation: 0,
        });
        Ok(Flow::Next)
    }
}

#[test]
fn decodes_opcode_and_signed_immediate() {
    let words = [0xFFFF_000C];
    let insn = Insn::decode(&words, 0, 0).unwrap();
    assert_eq!(insn.opcode, 0x000C);
    assert_eq!(insn.imm, -1);
    assert_eq!(insn.size_words, 1);
    assert!(insn.extra.is_empty());
}

#[test]
fn decodes_extra_words() {
    let words = [0x0000_0002, 0xDEAD_BEEF];
    let insn = Insn::decode(&words, 0, 1).unwrap();
    assert_eq!(insn.opcode, 0x0002);
    assert_eq!(insn.extra, vec![0xDEAD_BEEF]);
    assert_eq!(insn.size_words, 2);
}

#[test]
fn rejects_truncated_instruction() {
    let words = [0x0000_0002];
    let err = Insn::decode(&words, 0, 1).unwrap_err();
    assert!(matches!(err, Error::TruncatedInstruction { .. }));
}

#[test]
fn table_parses_notes_format() {
    let t = sample_table();
    assert_eq!(t.len(), 3);
    let s = t.get(0x002).unwrap();
    assert_eq!(s.extra_words, 1);
    assert_eq!(s.name, "skip_encoded_records");
    assert_eq!(s.handler_address, Some(0x200));
}

#[test]
fn table_accepts_aliases() {
    let t = OpcodeTable::parse_tsv("number\textra\thandler\tmnemonic\n0x001\t0\t0x123\tpush\n")
        .unwrap();
    let s = t.get(1).unwrap();
    assert_eq!(s.name, "push");
    assert_eq!(s.handler_address, Some(0x123));
}

#[test]
fn table_rejects_duplicates() {
    let tsv = "opcode\textra_words\tname\n0x001\t0\ta\n0x001\t0\tb\n";
    assert!(OpcodeTable::parse_tsv(tsv).is_err());
}

#[test]
fn disasm_reports_unknown_without_stopping() {
    let t = sample_table();
    let words = [0x0000_0000, 0x0000_00FF, 0x0000_0002, 0x1234_5678];
    let lines = disassemble(&words, &t, 0x80010000, 100).unwrap();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].known);
    assert!(!lines[1].known);
    assert_eq!(lines[1].name, "OP_0x00FF");
    assert_eq!(lines[2].size_words, 2);
    assert_eq!(lines[2].extra, vec![0x1234_5678]);
    assert_eq!(lines[2].address, 0x80010008);
}

#[test]
fn disasm_rejects_truncated_extra() {
    let t = sample_table();
    let words = [0x0000_0002];
    let err = disassemble(&words, &t, 0x80010000, 100).unwrap_err();
    assert!(matches!(err, Error::TruncatedInstruction { .. }));
}

#[test]
fn disasm_respects_max_instructions() {
    let t = sample_table();
    let words = [0, 0, 0];
    let lines = disassemble(&words, &t, 0, 1).unwrap();
    assert_eq!(lines.len(), 1);
}

#[test]
fn interpreter_dispatches_and_jumps() {
    let t = OpcodeTable::parse_tsv(
        "opcode\textra_words\tname\n0x001\t0\tset\n0x002\t0\tjump\n0x003\t0\thalt\n",
    )
    .unwrap();
    let words = [(7u32 << 16) | 1, (2u32 << 16) | 2, 3, 0];
    let mut vm = Vm::new(16);
    let mut i = Interpreter::new(t);
    i.register(1, Box::new(SetReg(1)));
    i.register(2, Box::new(JumpAbs));
    i.register(3, Box::new(Halt));

    let report = i.run(&words, &mut vm, 100).unwrap();
    assert!(report.halted);
    assert_eq!(vm.regs[1], 7);
    assert_eq!(vm.pc, 2);
    assert_eq!(report.steps, 3);
}

#[test]
fn interpreter_rejects_unknown_opcode_with_address() {
    let t = OpcodeTable::parse_tsv("opcode\textra_words\tname\n0x001\t0\tx\n").unwrap();
    let mut vm = Vm::with_base(0x80010000, 0);
    let err = Interpreter::new(t)
        .run(&[0x0000_00FF], &mut vm, 10)
        .unwrap_err();
    match err {
        Error::UnknownOpcode {
            opcode, address, ..
        } => {
            assert_eq!(opcode, 0x00FF);
            assert_eq!(address, 0x80010000);
        }
        other => panic!("error inesperado: {other:?}"),
    }
}

#[test]
fn interpreter_rejects_missing_handler() {
    let t = OpcodeTable::parse_tsv("opcode\textra_words\tname\n0x001\t0\tx\n").unwrap();
    let mut vm = Vm::new(0);
    let err = Interpreter::new(t).run(&[1], &mut vm, 10).unwrap_err();
    assert!(matches!(err, Error::NoHandler { .. }));
}

#[test]
fn interpreter_respects_step_limit() {
    let t = OpcodeTable::parse_tsv("opcode\textra_words\tname\n0x001\t0\tnop\n").unwrap();
    let mut vm = Vm::new(0);
    let mut i = Interpreter::new(t);
    i.register(1, Box::new(Nop));
    let err = i.run(&[1, 1], &mut vm, 1).unwrap_err();
    assert!(matches!(err, Error::StepLimit { .. }));
}

#[test]
fn interpreter_rejects_pc_out_of_range() {
    let t = sample_table();
    let mut vm = Vm::new(0);
    let err = Interpreter::new(t).run(&[], &mut vm, 10).unwrap_err();
    assert!(matches!(err, Error::PcOutOfRange { .. }));
}

#[test]
fn interpreter_records_triggers() {
    let t = OpcodeTable::parse_tsv(
        "opcode\textra_words\tname\n0x00c\t0\tregister_trigger\n0x003\t0\thalt\n",
    )
    .unwrap();
    let words = [(0x456u32 << 16) | 0x00c, 3];
    let mut vm = Vm::new(0);
    let mut i = Interpreter::new(t);
    i.register(0x00c, Box::new(RegisterTrigger));
    i.register(3, Box::new(Halt));
    let report = i.run(&words, &mut vm, 10).unwrap();
    assert!(report.halted);
    assert_eq!(vm.triggers.len(), 1);
    assert_eq!(vm.triggers[0].raw, 0x456);
}

#[test]
fn vm_bounds_globals_and_stack() {
    let mut vm = Vm::new(4);
    assert!(vm.set_global(4, 1).is_err());
    assert!(vm.global(4).is_err());
    assert!(vm.pop().is_err());
    vm.push(7).unwrap();
    assert_eq!(vm.pop().unwrap(), 7);
}

#[test]
fn scan_finds_code_after_header() {
    let t = OpcodeTable::parse_tsv("opcode\textra_words\tname\n0x000\t0\tempty\n").unwrap();
    let words = [0xFFFF_FFFFu32, 0xFFFF_FFFE, 0, 0, 0, 0, 0, 0, 0, 0];
    let r = hp1_asl::disasm::scan_start(&words, &t, 8, 4).unwrap();
    assert_eq!(r.start_word, 2);
    assert_eq!(r.known, 8);
    assert_eq!(r.unknown, 0);
    assert!(r.reached_end);
}

proptest! {
    #[test]
    fn disasm_never_panics(words in prop::collection::vec(any::<u32>(), 0..256)) {
        let t = sample_table();
        let _ = disassemble(&words, &t, 0x80010000, 1000);
    }
}
