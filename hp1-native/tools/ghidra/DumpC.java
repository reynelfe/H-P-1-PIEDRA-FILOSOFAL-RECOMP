// Handler del opcode 0x11 (salto) de la VM.
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Instruction;

public class DumpC extends GhidraScript {
    private void dumpRange(long start, long end) {
        println("===== RANGE 0x" + Long.toHexString(start) + "..0x" +
                Long.toHexString(end) + " =====");
        Address a = toAddr(start);
        Address last = toAddr(end);
        Instruction ins = getInstructionAt(a);
        if (ins == null)
            ins = getInstructionContaining(a);
        if (ins == null) {
            println("(sin instruccion)");
            return;
        }
        while (ins != null && ins.getAddress().compareTo(last) <= 0) {
            println(ins.getAddress() + "  " + ins.toString());
            ins = ins.getNext();
        }
    }

    @Override
    public void run() throws Exception {
        dumpRange(0x3EF38L, 0x3EFA8L);
    }
}
