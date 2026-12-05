import ghidra.app.script.GhidraScript;
import ghidra.program.model.symbol.Reference;
import ghidra.program.model.symbol.ReferenceIterator;

public class RefsTo extends GhidraScript {
    @Override
    public void run() throws Exception {
        long[] targets = {0x42560L, 0x6B400L, 0x6B450L};
        for (long t : targets) {
            println("===== REFS 0x" + Long.toHexString(t) + " =====");
            ReferenceIterator it = currentProgram.getReferenceManager()
                    .getReferencesTo(toAddr(t));
            while (it.hasNext()) {
                Reference r = it.next();
                println("  from " + r.getFromAddress() + " " + r.getReferenceType());
            }
        }
    }
}
