//! Núcleo de la VM ASL.
//!
//! La VM no incluye handlers del juego: cada opcode debe registrarse con una
//! implementación validada. Un opcode sin handler o fuera de la tabla produce
//! un error con dirección y pc; nunca se ignora en silencio.

use crate::decoder::Insn;
use crate::error::{Error, Result};
use crate::table::OpcodeTable;
use std::collections::HashMap;

pub const MAX_STACK: usize = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Next,
    /// Índice de palabra, no dirección de byte.
    Jump(usize),
    Halt,
}

pub trait Handler {
    fn execute(&mut self, vm: &mut Vm, insn: &Insn) -> Result<Flow>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trigger {
    pub kind: u32,
    pub raw: u32,
    pub continuation: u32,
}

#[derive(Debug, Clone)]
pub struct Vm {
    pub base: u32,
    pub pc: usize,
    pub regs: [i32; 32],
    pub hi: i32,
    pub lo: i32,
    pub globals: Vec<i32>,
    pub stack: Vec<i32>,
    pub triggers: Vec<Trigger>,
    pub halted: bool,
    pub steps: u64,
}

impl Vm {
    pub fn new(globals: usize) -> Self {
        Self::with_base(0, globals)
    }

    pub fn with_base(base: u32, globals: usize) -> Self {
        Self {
            base,
            pc: 0,
            regs: [0; 32],
            hi: 0,
            lo: 0,
            globals: vec![0; globals],
            stack: Vec::new(),
            triggers: Vec::new(),
            halted: false,
            steps: 0,
        }
    }

    pub fn address(&self) -> u32 {
        Insn::address(self.base, self.pc)
    }

    pub fn push(&mut self, value: i32) -> Result<()> {
        if self.stack.len() >= MAX_STACK {
            return Err(Error::Stack(format!("desbordamiento (máximo {MAX_STACK})")));
        }
        self.stack.push(value);
        Ok(())
    }

    pub fn pop(&mut self) -> Result<i32> {
        self.stack
            .pop()
            .ok_or_else(|| Error::Stack("underflow".to_string()))
    }

    pub fn global(&self, index: usize) -> Result<i32> {
        self.globals
            .get(index)
            .copied()
            .ok_or_else(|| Error::Format(format!("global {index} fuera de rango")))
    }

    pub fn set_global(&mut self, index: usize, value: i32) -> Result<()> {
        let slot = self
            .globals
            .get_mut(index)
            .ok_or_else(|| Error::Format(format!("global {index} fuera de rango")))?;
        *slot = value;
        Ok(())
    }

    pub fn reg(&self, index: usize) -> Result<i32> {
        self.regs
            .get(index)
            .copied()
            .ok_or_else(|| Error::Format(format!("registro r{index} fuera de rango")))
    }

    pub fn set_reg(&mut self, index: usize, value: i32) -> Result<()> {
        let slot = self
            .regs
            .get_mut(index)
            .ok_or_else(|| Error::Format(format!("registro r{index} fuera de rango")))?;
        *slot = value;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunReport {
    pub steps: u64,
    pub halted: bool,
    pub pc: usize,
    pub address: u32,
}

pub struct Interpreter {
    table: OpcodeTable,
    handlers: HashMap<u16, Box<dyn Handler>>,
}

impl Interpreter {
    pub fn new(table: OpcodeTable) -> Self {
        Self {
            table,
            handlers: HashMap::new(),
        }
    }

    pub fn register(&mut self, opcode: u16, handler: Box<dyn Handler>) -> Option<Box<dyn Handler>> {
        self.handlers.insert(opcode, handler)
    }

    pub fn run(&mut self, words: &[u32], vm: &mut Vm, max_steps: u64) -> Result<RunReport> {
        vm.halted = false;
        vm.steps = 0;
        loop {
            if vm.steps >= max_steps {
                return Err(Error::StepLimit {
                    pc: vm.pc,
                    address: vm.address(),
                });
            }
            if vm.pc >= words.len() {
                return Err(Error::PcOutOfRange {
                    pc: vm.pc,
                    len: words.len(),
                });
            }

            let word = words[vm.pc];
            let opcode = (word & 0xFFFF) as u16;
            let spec = self
                .table
                .get(opcode)
                .cloned()
                .ok_or(Error::UnknownOpcode {
                    opcode,
                    pc: vm.pc,
                    address: vm.address(),
                })?;
            let insn = Insn::decode(words, vm.pc, spec.extra_words as usize)?;
            let handler = self
                .handlers
                .get_mut(&opcode)
                .ok_or_else(|| Error::NoHandler {
                    opcode,
                    name: spec.name.clone(),
                    pc: vm.pc,
                    address: vm.address(),
                })?;

            let flow = handler.execute(vm, &insn)?;
            vm.steps += 1;
            if vm.halted {
                return Ok(RunReport {
                    steps: vm.steps,
                    halted: true,
                    pc: vm.pc,
                    address: vm.address(),
                });
            }
            match flow {
                Flow::Next => {
                    vm.pc = vm
                        .pc
                        .checked_add(insn.size_words)
                        .ok_or_else(|| Error::Format("pc desbordado".to_string()))?;
                }
                Flow::Jump(target) => vm.pc = target,
                Flow::Halt => {
                    vm.halted = true;
                    return Ok(RunReport {
                        steps: vm.steps,
                        halted: true,
                        pc: vm.pc,
                        address: vm.address(),
                    });
                }
            }
        }
    }
}
