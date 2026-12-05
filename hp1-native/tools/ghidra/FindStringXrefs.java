// Busca referencias a las cadenas de CD de EURO2.GAM y muestra la función
// que las usa. Uso local; no escribe datos del juego en el repositorio.
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;
import ghidra.program.model.symbol.Reference;

public class FindStringXrefs extends GhidraScript {
    @Override
    public void run() throws Exception {
        long[] targets = {0x76D3CL, 0x7749CL, 0x80076D3CL, 0x8007749CL};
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
