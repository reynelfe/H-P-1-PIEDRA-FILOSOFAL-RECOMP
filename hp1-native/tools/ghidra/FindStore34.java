// Lista funciones que contienen un store con offset 0x34.
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.FunctionIterator;
import ghidra.program.model.listing.Instruction;
import ghidra.program.model.listing.InstructionIterator;

public class FindStore34 extends GhidraScript {
    @Override
    public void run() throws Exception {
        FunctionIterator fit =
                currentProgram.getFunctionManager().getFunctions(true);
        while (fit.hasNext()) {
            Function f = fit.next();
            InstructionIterator iit =
                    currentProgram.getListing().getInstructions(f.getBody(), true);
            while (iit.hasNext()) {
                Instruction ins = iit.next();
                String text = ins.toString();
                if ((text.startsWith("sw ") || text.startsWith("sh ") ||
                     text.startsWith("sb ")) &&
                    text.contains(",0x34(")) {
                    println(f.getEntryPoint() + " " + f.getName() + " :: " +
                            text);
                }
            }
        }
    }
}
