// Vuelca instrucciones de rangos concretos del loader y referencias a un global.
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Instruction;
import ghidra.program.model.symbol.Reference;
import ghidra.program.model.symbol.ReferenceIterator;

public class DumpLoaderRange extends GhidraScript {
    private void 
        Address a = toAddr(start);
        Address last = toAddr(end);
        Instruction ins = getInstructionAt(a);
        if (ins == null)
            ins = getInstructionContaining(a);
        if (ins == null) {
            println("(sin instruccion en 0x" + Long.toHexString(start) + ")");
            return;
        }
        while (ins != null && ins.getAddress().compareTo(last) <= 0) {
            println(ins.getAddress() + "  " + ins.toString());
            ins = ins.getNext();
        }
    }

    private void dumpRefs(long target) {
        println("===== REFS TO 0x" + Long.toHexString(target) + " =====");
        Address t = toAddr(target);
        ReferenceIterator it = currentProgram.getReferenceManager()
                .getReferencesTo(t);
        int n = 0;
        while (it.hasNext()) {
            Reference r = it.next();
            println("  from " + r.getFromAddress() + " type=" + r.getReferenceType());
            n++;
        }
        if (n == 0)
            println("  (sin referencias)");
    }

    @Override
    public void run() throws Exception {
        dumpRange(0x46e18L, 0x46f10L);
        

        
        
        
        
        
        
    }
}
