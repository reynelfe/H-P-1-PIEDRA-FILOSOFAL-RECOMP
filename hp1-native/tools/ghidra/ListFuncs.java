import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.FunctionIterator;

public class ListFuncs extends GhidraScript {
    @Override
    public void run() throws Exception {
        println("PROGRAM: " + currentProgram.getName() +
                " imageBase=" + currentProgram.getImageBase());
        long base = currentProgram.getImageBase().getOffset();
        int n = 0;
        FunctionIterator it = currentProgram.getFunctionManager().getFunctions(true);
        while (it.hasNext() && n < 8) {
            Function f = it.next();
            println("  " + f.getEntryPoint() + " " + f.getName());
            n++;
        }
        println("-- funciones 0x10c00..0x11000 --");
        it = currentProgram.getFunctionManager().getFunctions(true);
        while (it.hasNext()) {
            Function f = it.next();
            long a = f.getEntryPoint().getOffset();
            if (a >= base + 0x10c00 && a <= base + 0x11000)
                println("  " + f.getEntryPoint() + " " + f.getName());
        }
    }
}
