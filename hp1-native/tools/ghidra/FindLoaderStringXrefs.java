// Xrefs a las cadenas de nombres de fichero y errores del loader de HP1.
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;
import ghidra.program.model.symbol.Reference;

public class FindLoaderStringXrefs extends GhidraScript {
    @Override
    public void run() throws Exception {
        long[] targets = {
            0x10D608L, // cdrom:\EURO2.GAM;1
            0x10D6A0L, // POTTER.DIR;1
            0x10D6B0L, // POTTER.DAT;1
            0x10D104L, // CdSearchFile: searching %s...
            0x10D240L, // CD_cachefile: searching...
            0x10D280L, // CD_cachefile: %d files found
            0x10D564L, // CD_init:
            0x10D6C1L, // Couldn't open file: "%s"
            0x10D6E4L  // Can't find file: "%s"
        };
        for (long t : targets) {
            Address a = toAddr(t);
            println("=== xrefs to 0x" + Long.toHexString(t) + " ===");
            Reference[] refs = getReferencesTo(a);
            if (refs.length == 0) {
                println("  (sin referencias)");
                continue;
            }
            for (Reference r : refs) {
                Address from = r.getFromAddress();
                Function f = getFunctionContaining(from);
                String fn = (f != null)
                    ? f.getName() + " @0x" + Long.toHexString(f.getEntryPoint().getOffset())
                    : "?";
                println("  from 0x" + Long.toHexString(from.getOffset())
                        + " func=" + fn + " type=" + r.getReferenceType());
            }
        }
    }
}
