// Referencias cruzadas a los globales del estado principal y a las tablas de
// despacho del overlay PAL (EURO2.GAM importado como PS-X EXE en 0x80010000).
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;
import ghidra.program.model.mem.MemoryBlock;
import ghidra.program.model.symbol.Reference;
import ghidra.program.model.symbol.ReferenceIterator;

public class StateRefs extends GhidraScript {
    private void dumpRefs(long target) {
        Address a = toAddr(target);
        println("===== REFS 0x" + Long.toHexString(target) + " =====");
        ReferenceIterator it = currentProgram.getReferenceManager().getReferencesTo(a);
        int n = 0;
        while (it.hasNext()) {
            Reference r = it.next();
            Function f = getFunctionContaining(r.getFromAddress());
            println("  from " + r.getFromAddress() + " " + r.getReferenceType()
                    + " in " + (f == null ? "(no function)" : f.getName() + " @" + f.getEntryPoint()));
            n++;
        }
        println("  total=" + n);
    }

    @Override
    public void run() throws Exception {
        println("PROGRAM: " + currentProgram.getName()
                + " imageBase=" + currentProgram.getImageBase());
        for (MemoryBlock b : currentProgram.getMemory().getBlocks()) {
            println(String.format("  BLOCK %-16s %s..%s r=%b w=%b x=%b",
                    b.getName(), b.getStart(), b.getEnd(), b.isRead(), b.isWrite(), b.isExecute()));
        }
        long[] targets = {
            0x8007759CL, 0x800775A0L, 0x800775A4L, 0x80078E90L, 0x80078E8CL,
            0x8006B73CL, 0x8006B778L, 0x8006B7B4L, 0x80078D9CL
        };
        for (long t : targets) {
            dumpRefs(t);
        }
    }
}
