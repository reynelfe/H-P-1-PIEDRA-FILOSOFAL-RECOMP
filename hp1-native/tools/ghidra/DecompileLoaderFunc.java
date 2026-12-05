// Decompila funciones concretas del loader de HP1 para el bring-up.
import ghidra.app.decompiler.DecompInterface;
import ghidra.app.decompiler.DecompileResults;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;

public class DecompileLoaderFunc extends GhidraScript {
    @Override
    public void run() throws Exception {
        long[] targets = {0x3e7b4L, 0x3ecccL};
        DecompInterface ifc = new DecompInterface();
        ifc.openProgram(currentProgram);
        for (long t : targets) {
            Address a = toAddr(t);
            Function f = getFunctionAt(a);
            println("===== 0x" + Long.toHexString(t) + " " +
                    (f != null ? f.getName() : "(no function)") + " =====");
            if (f == null)
                continue;
            DecompileResults res = ifc.decompileFunction(f, 120, monitor);
            if (res.decompileCompleted() && res.getDecompiledFunction() != null)
                println(res.getDecompiledFunction().getC());
            else
                println("decompile failed: " + res.getErrorMessage());
        }
        ifc.dispose();
    }
}
