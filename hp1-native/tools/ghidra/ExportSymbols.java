// Exporta funciones de un programa Ghidra a CSV reproducible.
// Uso: ExportSymbols.java <salida.csv>
// No contiene datos del juego: solo direcciones, nombres y tamaños.

import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.FunctionManager;

import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;

public class ExportSymbols extends GhidraScript {

    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        if (args.length < 1) {
            println("uso: ExportSymbols.java <salida.csv>");
            return;
        }
        String outPath = args[0];

        FunctionManager fm = currentProgram.getFunctionManager();
        List<Function> functions = new ArrayList<>();
        fm.getFunctions(true).forEachRemaining(functions::add);
        functions.sort(Comparator.comparingLong(f -> f.getEntryPoint().getOffset()));

        try (PrintWriter w = new PrintWriter(outPath, "UTF-8")) {
            w.println("address,name,size,thunk,external,default_name");
            for (Function f : functions) {
                Address ep = f.getEntryPoint();
                long size = f.getBody().getNumAddresses();
                String name = f.getName();
                boolean auto = name.startsWith("FUN_")
                        || name.startsWith("LAB_")
                        || name.startsWith("SUB_")
                        || name.startsWith("thunk_FUN_");
                w.printf(
                        "0x%s,%s,%d,%s,%s,%s%n",
                        ep.toString(),
                        csv(name),
                        size,
                        f.isThunk(),
                        f.isExternal(),
                        auto);
            }
        }
        println("ExportSymbols: " + functions.size() + " funciones -> " + outPath);
    }

    private static String csv(String s) {
        if (s.contains(",") || s.contains("\"") || s.contains("\n")) {
            return "\"" + s.replace("\"", "\"\"") + "\"";
        }
        return s;
    }
}
