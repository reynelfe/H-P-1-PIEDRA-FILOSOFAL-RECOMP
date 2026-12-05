// Lista funciones cuyo nombre contiene un texto y las decompila.
import ghidra.app.decompiler.DecompInterface;
import ghidra.app.decompiler.DecompileResults;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.FunctionIterator;

public class FindFunc extends GhidraScript {
    @Override
    public void run() throws Exception {
        String needle = "Load";
        DecompInterface ifc = new DecompInterface();
        ifc.openProgram(currentProgram);
        FunctionIterator it = currentProgram.getFunctionManager().getFunctions(true);
        while (it.hasNext()) {
            Function f = it.next();
            if (f.getName().contains(needle)) {
                println("===== " + f.getEntryPoint() + " " + f.getName() + " =====");
                DecompileResults res = ifc.decompileFunction(f, 90, monitor);
                if (res.decompileCompleted() && res.getDecompiledFunction() != null)
                    println(res.getDecompiledFunction().getC());
            }
        }
        ifc.dispose();
    }
}
