// Busca instrucciones que usen un offset gp concreto.
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.FunctionIterator;
import ghidra.program.model.listing.Instruction;
import ghidra.program.model.listing.InstructionIterator;

public class FindGpOffset extends GhidraScript {
    @Override
    public void run() throws Exception {
        String[] needles = {"0x1b80(gp)", "0x1bac(gp)"};
        FunctionIterator fit =
                currentProgram.getFunctionManager().getFunctions(true);
        while (fit.hasNext()) {
            Function f = fit.next();
            InstructionIterator iit =
                    currentProgram.getListing().getInstructions(f.getBody(), true);
            while (iit.hasNext()) {
                Instruction ins = iit.next();
                String text = ins.toString();
                for (String n : needles) {
                    if (text.contains(n)) {
                        println(f.getEntryPoint() + " " + f.getName() + " :: " +
                                text);
                    }
                }
            }
        }
    }
}
