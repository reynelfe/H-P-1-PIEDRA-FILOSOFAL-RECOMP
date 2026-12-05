// Decompila funciones del overlay PAL por dirección (KUSEG, base 0x10000).
// Uso: -postScript DecompilePAL.java 0x26868 0x27780 ...
import ghidra.app.decompiler.DecompInterface;
import ghidra.app.decompiler.DecompileResults;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.FunctionManager;

public class DecompilePAL extends GhidraScript {
    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        FunctionManager fm = currentProgram.getFunctionManager();
        DecompInterface ifc = new DecompInterface();
        ifc.openProgram(currentProgram);
        for (String s : args) {
            long t = Long.decode(s);
            Address a = toAddr(t);
            Function f = fm.getFunctionAt(a);
            if (f == null) f = fm.getFunctionContaining(a);
            println("===== 0x" + Long.toHexString(t) + " "
                    + (f == null ? "(no function)" : f.getName() + " @" + f.getEntryPoint()) + " =====");
            if (f == null) {
                println("  (sin funcion; usa DumpRange)");
                continue;
            }
            DecompileResults res = ifc.decompileFunction(f, 180, monitor);
            if (res.decompileCompleted() && res.getDecompiledFunction() != null)
                println(res.getDecompiledFunction().getC());
            else
                println("  decompile failed: " + res.getErrorMessage());
        }
        ifc.dispose();
    }
}
