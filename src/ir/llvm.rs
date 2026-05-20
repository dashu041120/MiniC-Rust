use crate::ir::{Instruction, IrOp, IrProgram, Value};
use std::collections::{HashMap, HashSet};

/// Sanitize a variable name for use as an LLVM identifier.
/// Prefix with `_v_` to avoid conflicts with function names.
fn sanitize_name(name: &str) -> String {
    let s = name.replace('[', "_")
        .replace(']', "_")
        .replace('.', "_")
        .replace('-', "_");
    format!("_v_{}", s)
}

/// Sanitize a label name (no _v_ prefix).
fn sanitize_label(name: &str) -> String {
    name.replace('[', "_")
        .replace(']', "_")
        .replace('.', "_")
        .replace('-', "_")
}

/// Check if a function is a forward declaration (has no body)
fn is_forward_decl(instructions: &[Instruction], start: usize) -> bool {
    let mut i = start + 1;
    while i < instructions.len() {
        match &instructions[i].op {
            IrOp::Param => { i += 1; }
            IrOp::FuncEnd => return true,
            _ => return false,
        }
    }
    true
}

/// Check if there's a later non-empty definition of the given function
fn has_later_definition(instructions: &[Instruction], start: usize, func_name: &str) -> bool {
    let mut i = start + 1;
    while i < instructions.len() {
        if let IrOp::FuncBegin = &instructions[i].op {
            if let Some(Value::Var(name)) = &instructions[i].arg1 {
                if name == func_name && !is_forward_decl(instructions, i) {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

/// LLVM IR Generator - converts IR quadruples to LLVM IR text
pub struct LlvmGenerator {
    // Global string constants
    strings: Vec<Vec<u8>>, // raw bytes (null-terminated)
    string_counter: usize,
    // Function definitions
    funcs: Vec<LlvmFunc>,
    current_func: Option<usize>,
    // Track which functions have been defined
    defined_funcs: HashSet<String>,
    // Format string names
    fmt_s_name: String,  // "%s" format for string printing
    fmt_s_nl_name: String, // "%s\n" format for string printing with newline
    fmt_int_name: String,  // "%d" format for integers (no newline)
    fmt_int_nl_name: String, // "%d\n" format for integers with newline
    // Global declarations (printf, scanf, etc.)
    declarations: String,
}

struct LlvmFunc {
    name: String,
    is_void: bool,
    params: Vec<String>,      // parameter names
    entry_allocas: String,    // alloca instructions for entry block
    body: String,             // all other instructions
    // Tracking state during generation
    var_set: Vec<String>,     // all variable names that need alloca
    arrays: HashMap<String, usize>, // array base name -> size (max index + 1)
    temp_map: HashMap<usize, String>, // temp id -> LLVM register (%t0 -> %t0)
    param_buf: Vec<String>,   // collected Param values for next Call
    pending_param_decls: usize, // remaining Param decls after FuncBegin
    load_counter: usize,      // %v1, %v2, ...
    cmp_counter: usize,       // %cmp1, %cmp2, ...
    needs_terminator: bool,   // current block needs a terminator
    func_has_return: bool,    // function has a return instruction
    is_main: bool,
}

impl LlvmFunc {
    fn new(name: String) -> Self {
        let is_void = false; // will be set based on FuncBegin context
        let is_main = name == "main";
        Self {
            name,
            is_void,
            params: Vec::new(),
            entry_allocas: String::new(),
            body: String::new(),
            var_set: Vec::new(),
            arrays: HashMap::new(),
            temp_map: HashMap::new(),
            param_buf: Vec::new(),
            pending_param_decls: 0,
            load_counter: 0,
            cmp_counter: 0,
            needs_terminator: false,
            func_has_return: false,
            is_main,
        }
    }

    fn new_temp_reg(&mut self) -> String {
        self.load_counter += 1;
        format!("%v{}", self.load_counter)
    }

    fn new_cmp_reg(&mut self) -> String {
        self.cmp_counter += 1;
        format!("%cmp{}", self.cmp_counter)
    }
}

impl LlvmGenerator {
    pub fn new() -> Self {
        Self {
            strings: Vec::new(),
            string_counter: 0,
            funcs: Vec::new(),
            current_func: None,
            defined_funcs: HashSet::new(),
            fmt_s_name: String::new(),
            fmt_s_nl_name: String::new(),
            fmt_int_name: String::new(),
            fmt_int_nl_name: String::new(),
            declarations: String::new(),
        }
    }

    /// Add a string constant and return its global name (@.str.N)
    fn add_string(&mut self, s: &str) -> String {
        let idx = self.string_counter;
        self.string_counter += 1;
        let mut bytes = s.as_bytes().to_vec();
        bytes.push(0); // null-terminate
        self.strings.push(bytes);
        format!("@.str.{}", idx)
    }

    /// Add a format string constant and return its global name
    fn add_format(&mut self, fmt: &str) -> String {
        self.add_string(fmt)
    }

    /// Get the current function being generated
    fn cur(&mut self) -> &mut LlvmFunc {
        self.funcs.last_mut().expect("no current function")
    }

    /// Emit an instruction to the current function's body
    fn emit(&mut self, line: &str) {
        self.cur().body.push_str(line);
        self.cur().body.push('\n');
    }

    /// Load a Value into an LLVM register. Returns the register/value string.
    fn load_value(&mut self, val: &Value) -> String {
        match val {
            Value::IntConst(n) => n.to_string(),
            Value::FloatConst(n) => format!("{}", *n as i32), // truncate to int
            Value::Temp(id) => {
                format!("%t{}", id)
            }
            Value::Var(name) => {
                let sname = sanitize_name(name);
                let reg = self.cur().new_temp_reg();
                self.emit(&format!("  {} = load i32, ptr %{}", reg, sname));
                reg
            }
            Value::StringConst(s) => {
                // String constants: return the global name
                let global = self.add_string(s);
                format!("i8* {}", global)
            }
            Value::Label(_) => String::new(),
        }
    }

    /// Load a Value and return just the i32 register/value string (for arithmetic)
    fn load_i32(&mut self, val: &Value) -> String {
        match val {
            Value::IntConst(n) => n.to_string(),
            Value::FloatConst(n) => format!("{}", *n as i32),
            Value::Temp(id) => format!("%t{}", id),
            Value::Var(name) => {
                let sname = sanitize_name(name);
                let reg = self.cur().new_temp_reg();
                self.emit(&format!("  {} = load i32, ptr %{}", reg, sname));
                reg
            }
            Value::StringConst(_) => "0".to_string(),
            Value::Label(_) => "0".to_string(),
        }
    }

    /// Check if a Value is a variable (needs alloca)
    fn is_var(val: &Value) -> bool {
        matches!(val, Value::Var(_))
    }

    /// Get variable name from Value if it's a Var
    fn var_name(val: &Value) -> Option<&str> {
        match val {
            Value::Var(name) => Some(name),
            _ => None,
        }
    }

    /// Ensure a variable has an alloca (add to var_set if not already)
    fn ensure_var(&mut self, name: &str) {
        let sname = sanitize_name(name);
        let f = self.cur();
        if !f.var_set.contains(&sname) {
            f.var_set.push(sname);
        }
    }

    /// Check if a function is void based on the IR
    fn detect_void_func(instructions: &[Instruction], start: usize) -> bool {
        // Look for FuncEnd to find the function range
        let mut depth = 0;
        for inst in &instructions[start..] {
            match &inst.op {
                IrOp::FuncBegin => depth += 1,
                IrOp::FuncEnd => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                IrOp::Return => {
                    if inst.arg1.is_none() {
                        return true; // return without value = void
                    }
                }
                _ => {}
            }
        }
        false
    }

    /// Collect all variable names from a function's instructions
    fn collect_vars(instructions: &[Instruction], start: usize) -> (Vec<String>, HashMap<String, usize>) {
        let mut vars = Vec::new();
        let mut arrays: HashMap<String, usize> = HashMap::new();
        let mut depth = 0;
        for inst in &instructions[start..] {
            match &inst.op {
                IrOp::FuncBegin => depth += 1,
                IrOp::FuncEnd => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {
                    for val in [&inst.arg1, &inst.arg2, &inst.result] {
                        if let Some(Value::Var(name)) = val {
                            // Check if this is an array element (e.g., "a[5]")
                            if let Some(bracket_pos) = name.find('[') {
                                let base_name = &name[..bracket_pos];
                                let idx_str = &name[bracket_pos+1..name.len()-1];
                                if let Ok(idx) = idx_str.parse::<usize>() {
                                    let sbase = sanitize_name(base_name);
                                    let entry = arrays.entry(sbase).or_insert(0);
                                    if idx + 1 > *entry {
                                        *entry = idx + 1;
                                    }
                                }
                            } else {
                                let sname = sanitize_name(name);
                                if !vars.contains(&sname) {
                                    vars.push(sname);
                                }
                            }
                        }
                    }
                }
            }
        }
        (vars, arrays)
    }

    /// Generate LLVM IR from the program
    pub fn generate(&mut self, program: &IrProgram) -> String {
        let instructions = &program.instructions;

        // Pre-collect all function names and their return types
        let mut func_returns_void: HashMap<String, bool> = HashMap::new();
        for inst in instructions {
            if inst.op == IrOp::FuncBegin {
                if let Some(Value::Var(name)) = &inst.arg1 {
                    let is_void = Self::detect_void_func(instructions, 0);
                    func_returns_void.insert(name.clone(), is_void);
                }
            }
        }

        // First pass: detect which functions are void
        // We need to scan the IR more carefully
        func_returns_void.clear();
        let mut i = 0;
        while i < instructions.len() {
            if instructions[i].op == IrOp::FuncBegin {
                if let Some(Value::Var(name)) = &instructions[i].arg1 {
                    let is_void = Self::detect_void_func(instructions, i);
                    func_returns_void.insert(name.clone(), is_void);
                }
            }
            i += 1;
        }

        // Add standard declarations
        self.declarations.push_str("declare i32 @printf(i8*, ...)\n");
        self.declarations.push_str("declare i32 @scanf(i8*, ...)\n");
        self.declarations.push_str("\n");

        // Add format strings for I/O
        let fmt_d_nl = self.add_format("%d\n");    // printf integers with newline
        let fmt_d = self.add_format("%d");         // printf integers (no newline) / scanf integers
        let _fmt_space = self.add_format(" ");     // printf space
        let _fmt_newline = self.add_format("\n");  // printf newline only
        let fmt_s = self.add_format("%s");         // printf strings
        let fmt_s_nl = self.add_format("%s\n");    // printf strings with newline
        self.fmt_s_name = fmt_s;
        self.fmt_s_nl_name = fmt_s_nl;
        self.fmt_int_name = fmt_d;
        self.fmt_int_nl_name = fmt_d_nl;

        // Process functions
        i = 0;
        while i < instructions.len() {
            match &instructions[i].op {
                IrOp::FuncBegin => {
                    let func_name = instructions[i]
                        .arg1
                        .as_ref()
                        .map(|v| v.to_string())
                        .unwrap_or_default();

                    // Skip forward declarations only if there's a later real definition
                    if is_forward_decl(instructions, i) && has_later_definition(instructions, i, &func_name) {
                        // Skip to FuncEnd
                        let mut depth = 1;
                        i += 1;
                        while i < instructions.len() && depth > 0 {
                            match &instructions[i].op {
                                IrOp::FuncBegin => depth += 1,
                                IrOp::FuncEnd => depth -= 1,
                                _ => {}
                            }
                            i += 1;
                        }
                        continue;
                    }

                    // Skip duplicate function definitions
                    if self.defined_funcs.contains(&func_name) {
                        // Skip to FuncEnd
                        let mut depth = 1;
                        i += 1;
                        while i < instructions.len() && depth > 0 {
                            match &instructions[i].op {
                                IrOp::FuncBegin => depth += 1,
                                IrOp::FuncEnd => depth -= 1,
                                _ => {}
                            }
                            i += 1;
                        }
                        continue;
                    }

                    let is_void = func_returns_void.get(&func_name).copied().unwrap_or(false);
                    let is_main = func_name == "main";

                    let mut func = LlvmFunc::new(func_name.clone());
                    func.is_void = is_void;
                    func.is_main = is_main;

                    // Collect parameters from subsequent Param instructions
                    let mut params = Vec::new();
                    let mut j = i + 1;
                    while j < instructions.len() {
                        if instructions[j].op == IrOp::Param {
                            // Check if this is a function parameter (comes before any non-Param instruction)
                            // or a call argument (comes after other instructions)
                            // We distinguish by checking if there's a Call or other instruction between FuncBegin and this Param
                            break;
                        }
                        if instructions[j].op == IrOp::FuncEnd || instructions[j].op == IrOp::FuncBegin {
                            break;
                        }
                        j += 1;
                    }

                    // Actually, let's collect params differently
                    // After FuncBegin, consecutive Param instructions are function parameters
                    let mut k = i + 1;
                    while k < instructions.len() && instructions[k].op == IrOp::Param {
                        if let Some(Value::Var(name)) = &instructions[k].arg1 {
                            params.push(name.clone());
                        }
                        k += 1;
                    }
                    func.params = params.clone();
                    func.pending_param_decls = params.len();

                    // Collect all variables and arrays
                    let (vars, arrays) = Self::collect_vars(instructions, i);
                    func.var_set = vars;
                    func.arrays = arrays;

                    self.funcs.push(func);
                    self.defined_funcs.insert(func_name.clone());
                    self.current_func = Some(self.funcs.len() - 1);

                    // Generate entry allocas
                    let mut allocas = String::new();

                    // Parameter allocas
                    for (idx, pname) in params.iter().enumerate() {
                        let sname = sanitize_name(pname);
                        allocas.push_str(&format!("  %{} = alloca i32\n", sname));
                        allocas.push_str(&format!(
                            "  store i32 %p_{}, ptr %{}\n",
                            idx, sname
                        ));
                    }

                    // Variable allocas (excluding params already handled and array bases)
                    let arrays = self.cur().arrays.clone();
                    for var in &self.cur().var_set {
                        if !params.iter().any(|p| sanitize_name(p) == *var) && !arrays.contains_key(var) {
                            allocas.push_str(&format!("  %{} = alloca i32\n", var));
                        }
                    }

                    // Array allocas - allocate as [N x i32]
                    let arrays = self.cur().arrays.clone();
                    for (arr_name, size) in &arrays {
                        allocas.push_str(&format!("  %{} = alloca [{} x i32]\n", arr_name, size));
                    }

                    self.cur().entry_allocas = allocas;
                }
                IrOp::FuncEnd => {
                    // Ensure function ends with a return
                    if !self.cur().func_has_return {
                        if self.cur().is_void {
                            self.emit("  ret void");
                        } else if self.cur().is_main {
                            self.emit("  ret i32 0");
                        } else {
                            self.emit("  ret i32 0");
                        }
                    }
                }
                IrOp::Param => {
                    // Param instructions are handled in two contexts:
                    // 1. Function parameters right after FuncBegin: skip
                    // 2. Call arguments elsewhere: collect for next Call
                    if self.cur().pending_param_decls > 0 {
                        self.cur().pending_param_decls -= 1;
                    } else if let Some(val) = &instructions[i].arg1 {
                        match val {
                            Value::StringConst(s) => {
                                let global = self.add_string(s);
                                self.cur().param_buf.push(format!("i8* {}", global));
                            }
                            _ => {
                                let loaded = self.load_i32(val);
                                self.cur().param_buf.push(loaded);
                            }
                        }
                    }
                }
                IrOp::Label => {
                    // If previous block needs a terminator, add implicit fall-through
                    if self.funcs.last().map(|f| f.needs_terminator).unwrap_or(false) {
                        if let Some(Value::Label(name)) = &instructions[i].arg1 {
                            let label = sanitize_label(name);
                            self.emit(&format!("  br label %{}", label));
                        }
                    }
                    if let Some(Value::Label(name)) = &instructions[i].arg1 {
                        let label = sanitize_label(name);
                        self.emit(&format!("{}:", label));
                        self.funcs.last_mut().unwrap().needs_terminator = true;
                    }
                }
                IrOp::Jump => {
                    if let Some(Value::Label(target)) = &instructions[i].arg1 {
                        let target = sanitize_label(target);
                        self.emit(&format!("  br label %{}", target));
                        self.funcs.last_mut().unwrap().needs_terminator = false;
                    }
                }
                IrOp::CJump => {
                    let cond_str = if let Some(cond_val) = &instructions[i].arg1 {
                        self.load_i32(cond_val)
                    } else {
                        "0".to_string()
                    };
                    let true_label = instructions[i]
                        .arg2
                        .as_ref()
                        .map(|v| sanitize_label(&v.to_string()))
                        .unwrap_or_default();
                    let false_label = instructions[i]
                        .result
                        .as_ref()
                        .map(|v| sanitize_label(&v.to_string()))
                        .unwrap_or_default();

                    // Convert i32 to i1 for branch
                    let cmp_reg = self.cur().new_cmp_reg();
                    self.emit(&format!(
                        "  {} = icmp ne i32 {}, 0",
                        cmp_reg, cond_str
                    ));
                    self.emit(&format!(
                        "  br i1 {}, label %{}, label %{}",
                        cmp_reg, true_label, false_label
                    ));
                    self.funcs.last_mut().unwrap().needs_terminator = false;
                }
                IrOp::Add | IrOp::Sub | IrOp::Mul | IrOp::Div | IrOp::Mod => {
                    let llvm_op = match &instructions[i].op {
                        IrOp::Add => "add",
                        IrOp::Sub => "sub",
                        IrOp::Mul => "mul",
                        IrOp::Div => "sdiv",
                        IrOp::Mod => "srem",
                        _ => unreachable!(),
                    };
                    let left = self.load_i32(instructions[i].arg1.as_ref().unwrap());
                    let right = self.load_i32(instructions[i].arg2.as_ref().unwrap());
                    let result = instructions[i].result.as_ref().unwrap();

                    match result {
                        Value::Temp(id) => {
                            self.emit(&format!(
                                "  %t{} = {} i32 {}, {}",
                                id, llvm_op, left, right
                            ));
                        }
                        Value::Var(name) => {
                            let sname = sanitize_name(name);
                            let reg = self.cur().new_temp_reg();
                            self.emit(&format!(
                                "  {} = {} i32 {}, {}",
                                reg, llvm_op, left, right
                            ));
                            self.emit(&format!("  store i32 {}, ptr %{}", reg, sname));
                        }
                        _ => {}
                    }
                    self.funcs.last_mut().unwrap().needs_terminator = true;
                }
                IrOp::Neg => {
                    let operand = self.load_i32(instructions[i].arg1.as_ref().unwrap());
                    let result = instructions[i].result.as_ref().unwrap();
                    match result {
                        Value::Temp(id) => {
                            self.emit(&format!(
                                "  %t{} = sub i32 0, {}",
                                id, operand
                            ));
                        }
                        Value::Var(name) => {
                            let sname = sanitize_name(name);
                            let reg = self.cur().new_temp_reg();
                            self.emit(&format!("  {} = sub i32 0, {}", reg, operand));
                            self.emit(&format!("  store i32 {}, ptr %{}", reg, sname));
                        }
                        _ => {}
                    }
                    self.funcs.last_mut().unwrap().needs_terminator = true;
                }
                IrOp::Not => {
                    let operand = self.load_i32(instructions[i].arg1.as_ref().unwrap());
                    let result = instructions[i].result.as_ref().unwrap();
                    // Not: if operand == 0, result = 1, else result = 0
                    // xor i32 %x, 1 gives wrong result for non-1 values
                    // Use: icmp eq i32 %x, 0 -> i1, then zext to i32
                    let cmp = self.cur().new_cmp_reg();
                    self.emit(&format!(
                        "  {} = icmp eq i32 {}, 0",
                        cmp, operand
                    ));
                    match result {
                        Value::Temp(id) => {
                            self.emit(&format!(
                                "  %t{} = zext i1 {} to i32",
                                id, cmp
                            ));
                        }
                        Value::Var(name) => {
                            let sname = sanitize_name(name);
                            let reg = self.cur().new_temp_reg();
                            self.emit(&format!("  {} = zext i1 {} to i32", reg, cmp));
                            self.emit(&format!("  store i32 {}, ptr %{}", reg, sname));
                        }
                        _ => {}
                    }
                    self.funcs.last_mut().unwrap().needs_terminator = true;
                }
                IrOp::And => {
                    let left = self.load_i32(instructions[i].arg1.as_ref().unwrap());
                    let right = self.load_i32(instructions[i].arg2.as_ref().unwrap());
                    let result = instructions[i].result.as_ref().unwrap();
                    // Logical AND: (left != 0) && (right != 0) ? 1 : 0
                    let cmp_l = self.cur().new_cmp_reg();
                    self.emit(&format!("  {} = icmp ne i32 {}, 0", cmp_l, left));
                    let cmp_r = self.cur().new_cmp_reg();
                    self.emit(&format!("  {} = icmp ne i32 {}, 0", cmp_r, right));
                    let cmp_and = self.cur().new_cmp_reg();
                    self.emit(&format!("  {} = and i1 {}, {}", cmp_and, cmp_l, cmp_r));
                    match result {
                        Value::Temp(id) => {
                            self.emit(&format!(
                                "  %t{} = zext i1 {} to i32",
                                id, cmp_and
                            ));
                        }
                        Value::Var(name) => {
                            let sname = sanitize_name(name);
                            let reg = self.cur().new_temp_reg();
                            self.emit(&format!("  {} = zext i1 {} to i32", reg, cmp_and));
                            self.emit(&format!("  store i32 {}, ptr %{}", reg, sname));
                        }
                        _ => {}
                    }
                    self.funcs.last_mut().unwrap().needs_terminator = true;
                }
                IrOp::Or => {
                    let left = self.load_i32(instructions[i].arg1.as_ref().unwrap());
                    let right = self.load_i32(instructions[i].arg2.as_ref().unwrap());
                    let result = instructions[i].result.as_ref().unwrap();
                    // Logical OR: (left != 0) || (right != 0) ? 1 : 0
                    let cmp_l = self.cur().new_cmp_reg();
                    self.emit(&format!("  {} = icmp ne i32 {}, 0", cmp_l, left));
                    let cmp_r = self.cur().new_cmp_reg();
                    self.emit(&format!("  {} = icmp ne i32 {}, 0", cmp_r, right));
                    let cmp_or = self.cur().new_cmp_reg();
                    self.emit(&format!("  {} = or i1 {}, {}", cmp_or, cmp_l, cmp_r));
                    match result {
                        Value::Temp(id) => {
                            self.emit(&format!(
                                "  %t{} = zext i1 {} to i32",
                                id, cmp_or
                            ));
                        }
                        Value::Var(name) => {
                            let sname = sanitize_name(name);
                            let reg = self.cur().new_temp_reg();
                            self.emit(&format!("  {} = zext i1 {} to i32", reg, cmp_or));
                            self.emit(&format!("  store i32 {}, ptr %{}", reg, sname));
                        }
                        _ => {}
                    }
                    self.funcs.last_mut().unwrap().needs_terminator = true;
                }
                IrOp::Eq | IrOp::Ne | IrOp::Lt | IrOp::Gt | IrOp::Le | IrOp::Ge => {
                    let pred = match &instructions[i].op {
                        IrOp::Eq => "eq",
                        IrOp::Ne => "ne",
                        IrOp::Lt => "slt",
                        IrOp::Gt => "sgt",
                        IrOp::Le => "sle",
                        IrOp::Ge => "sge",
                        _ => unreachable!(),
                    };
                    let left = self.load_i32(instructions[i].arg1.as_ref().unwrap());
                    let right = self.load_i32(instructions[i].arg2.as_ref().unwrap());
                    let result = instructions[i].result.as_ref().unwrap();

                    let cmp = self.cur().new_cmp_reg();
                    self.emit(&format!(
                        "  {} = icmp {} i32 {}, {}",
                        cmp, pred, left, right
                    ));

                    match result {
                        Value::Temp(id) => {
                            self.emit(&format!(
                                "  %t{} = zext i1 {} to i32",
                                id, cmp
                            ));
                        }
                        Value::Var(name) => {
                            let sname = sanitize_name(name);
                            let reg = self.cur().new_temp_reg();
                            self.emit(&format!("  {} = zext i1 {} to i32", reg, cmp));
                            self.emit(&format!("  store i32 {}, ptr %{}", reg, sname));
                        }
                        _ => {}
                    }
                    self.funcs.last_mut().unwrap().needs_terminator = true;
                }
                IrOp::Assign => {
                    let src = instructions[i].arg1.as_ref().unwrap();
                    let dst = instructions[i].result.as_ref().unwrap();

                    match dst {
                        Value::Temp(id) => {
                            // Assigning to a temp: use add X, 0 idiom
                            let src_val = self.load_i32(src);
                            self.emit(&format!(
                                "  %t{} = add i32 {}, 0",
                                id, src_val
                            ));
                        }
                        Value::Var(name) => {
                            // Check if this is an array element (e.g., "a[0]")
                            if let Some(bracket_pos) = name.find('[') {
                                // Array element store
                                let base_name = &name[..bracket_pos];
                                let idx_str = &name[bracket_pos+1..name.len()-1];
                                let sbase = sanitize_name(base_name);
                                let arr_size = self.cur().arrays.get(&sbase).copied().unwrap_or(50);
                                let elem_ptr = self.cur().new_temp_reg();
                                self.emit(&format!(
                                    "  {} = getelementptr [{} x i32], ptr %{}, i32 0, i32 {}",
                                    elem_ptr, arr_size, sbase, idx_str
                                ));
                                let src_val = self.load_i32(src);
                                self.emit(&format!(
                                    "  store i32 {}, ptr {}",
                                    src_val, elem_ptr
                                ));
                            } else {
                                let sname = sanitize_name(name);
                                match src {
                                    Value::IntConst(n) => {
                                        self.emit(&format!(
                                            "  store i32 {}, ptr %{}",
                                            n, sname
                                        ));
                                    }
                                    Value::FloatConst(n) => {
                                        self.emit(&format!(
                                            "  store i32 {}, ptr %{}",
                                            *n as i32, sname
                                        ));
                                    }
                                    Value::Temp(tid) => {
                                        self.emit(&format!(
                                            "  store i32 %t{}, ptr %{}",
                                            tid, sname
                                        ));
                                    }
                                    Value::Var(src_name) => {
                                        let src_sname = sanitize_name(src_name);
                                        let reg = self.cur().new_temp_reg();
                                        self.emit(&format!(
                                            "  {} = load i32, ptr %{}",
                                            reg, src_sname
                                        ));
                                        self.emit(&format!(
                                            "  store i32 {}, ptr %{}",
                                            reg, sname
                                        ));
                                    }
                                    _ => {}
                                }
                            }
                        }
                        _ => {}
                    }
                    self.funcs.last_mut().unwrap().needs_terminator = true;
                }
                IrOp::Load => {
                    // Load array element: result = arg1[arg2]
                    // arg1 is array name (Var), arg2 is index
                    let arr_name = instructions[i]
                        .arg1
                        .as_ref()
                        .map(|v| v.to_string())
                        .unwrap_or_default();
                    let idx = self.load_i32(instructions[i].arg2.as_ref().unwrap());
                    let result = instructions[i].result.as_ref().unwrap();
                    let sname = sanitize_name(&arr_name);

                    // Use getelementptr to access array element
                    let elem_ptr = self.cur().new_temp_reg();
                    let arr_size = self.cur().arrays.get(&sname).copied().unwrap_or(50);
                    self.emit(&format!(
                        "  {} = getelementptr [{} x i32], ptr %{}, i32 0, i32 {}",
                        elem_ptr, arr_size, sname, idx
                    ));

                    match result {
                        Value::Temp(id) => {
                            self.emit(&format!(
                                "  %t{} = load i32, ptr {}",
                                id, elem_ptr
                            ));
                        }
                        Value::Var(name) => {
                            let vsname = sanitize_name(name);
                            let reg = self.cur().new_temp_reg();
                            self.emit(&format!(
                                "  {} = load i32, ptr {}",
                                reg, elem_ptr
                            ));
                            self.emit(&format!(
                                "  store i32 {}, ptr %{}",
                                reg, vsname
                            ));
                        }
                        _ => {}
                    }
                    self.funcs.last_mut().unwrap().needs_terminator = true;
                }
                IrOp::Store => {
                    // Store to array element: result[arg2] = arg1
                    let val = self.load_i32(instructions[i].arg1.as_ref().unwrap());
                    let idx = self.load_i32(instructions[i].arg2.as_ref().unwrap());
                    let arr_name = instructions[i]
                        .result
                        .as_ref()
                        .map(|v| v.to_string())
                        .unwrap_or_default();
                    let sname = sanitize_name(&arr_name);

                    // Use getelementptr to access array element
                    let elem_ptr = self.cur().new_temp_reg();
                    let arr_size = self.cur().arrays.get(&sname).copied().unwrap_or(50);
                    self.emit(&format!(
                        "  {} = getelementptr [{} x i32], ptr %{}, i32 0, i32 {}",
                        elem_ptr, arr_size, sname, idx
                    ));

                    self.emit(&format!(
                        "  store i32 {}, ptr {}",
                        val, elem_ptr
                    ));
                    self.funcs.last_mut().unwrap().needs_terminator = true;
                }
                IrOp::Call => {
                    let func_name = instructions[i]
                        .arg1
                        .as_ref()
                        .map(|v| v.to_string())
                        .unwrap_or_default();
                    let _arg_count = instructions[i]
                        .arg2
                        .as_ref()
                        .map(|v| match v {
                            Value::IntConst(n) => *n as usize,
                            _ => 0,
                        })
                        .unwrap_or(0);
                    let result = instructions[i].result.as_ref().unwrap();

                    // Drain param_buf first to avoid borrow issues
                    let params: Vec<String> = self.funcs.last_mut().unwrap().param_buf.drain(..).collect();

                    // Handle built-in functions
                    if func_name == "print" || func_name == "write" {
                        let is_print = func_name == "print";
                        let fmt_int = if is_print {
                            self.fmt_int_nl_name.clone()
                        } else {
                            self.fmt_int_name.clone()
                        };
                        let fmt_str = if is_print {
                            self.fmt_s_nl_name.clone()
                        } else {
                            self.fmt_s_name.clone()
                        };
                        if let Some(val) = params.first() {
                            if val.starts_with("i8*") {
                                let str_name = val.strip_prefix("i8* ").unwrap_or(val);
                                self.emit(&format!(
                                    "  call i32 (i8*, ...) @printf(i8* {}, i8* {})",
                                    fmt_str, str_name
                                ));
                            } else {
                                self.emit(&format!(
                                    "  call i32 (i8*, ...) @printf(i8* {}, i32 {})",
                                    fmt_int, val
                                ));
                            }
                        }
                        if let Value::Temp(id) = result {
                            self.emit(&format!("  %t{} = add i32 0, 0", id));
                        }
                    } else if func_name == "input" || func_name == "read" {
                        let load_ctr = self.funcs.last_mut().unwrap().load_counter;
                        self.funcs.last_mut().unwrap().load_counter += 1;
                        let tmp_var = format!("_input_{}", load_ctr);
                        self.emit(&format!("  %{} = alloca i32", tmp_var));
                        let fmt_in = self.fmt_int_name.clone();
                        self.emit(&format!(
                            "  call i32 (i8*, ...) @scanf(i8* {}, ptr %{})",
                            fmt_in, tmp_var
                        ));
                        match result {
                            Value::Temp(id) => {
                                self.emit(&format!(
                                    "  %t{} = load i32, ptr %{}",
                                    id, tmp_var
                                ));
                            }
                            Value::Var(name) => {
                                let sname = sanitize_name(name);
                                let reg = self.funcs.last_mut().unwrap().new_temp_reg();
                                self.emit(&format!(
                                    "  {} = load i32, ptr %{}",
                                    reg, tmp_var
                                ));
                                self.emit(&format!(
                                    "  store i32 {}, ptr %{}",
                                    reg, sname
                                ));
                            }
                            _ => {}
                        }
                    } else {
                        let typed_args: Vec<String> = params.iter().map(|a| format!("i32 {}", a)).collect();
                        let args_str = typed_args.join(", ");
                        let ret_type = if func_returns_void.get(&func_name).copied().unwrap_or(false) {
                            "void"
                        } else {
                            "i32"
                        };
                        match result {
                            Value::Temp(id) => {
                                if ret_type == "void" {
                                    self.emit(&format!(
                                        "  call {} @{}({})",
                                        ret_type, func_name, args_str
                                    ));
                                    self.emit(&format!("  %t{} = add i32 0, 0", id));
                                } else {
                                    self.emit(&format!(
                                        "  %t{} = call i32 @{}({})",
                                        id, func_name, args_str
                                    ));
                                }
                            }
                            Value::Var(name) => {
                                let sname = sanitize_name(name);
                                if ret_type == "void" {
                                    self.emit(&format!(
                                        "  call void @{}({})",
                                        func_name, args_str
                                    ));
                                } else {
                                    let reg = self.funcs.last_mut().unwrap().new_temp_reg();
                                    self.emit(&format!(
                                        "  {} = call i32 @{}({})",
                                        reg, func_name, args_str
                                    ));
                                    self.emit(&format!(
                                        "  store i32 {}, ptr %{}",
                                        reg, sname
                                    ));
                                }
                            }
                            _ => {
                                self.emit(&format!(
                                    "  call {} @{}({})",
                                    ret_type, func_name, args_str
                                ));
                            }
                        }
                    }
                    self.funcs.last_mut().unwrap().needs_terminator = true;
                }
                IrOp::Return => {
                    if let Some(val) = &instructions[i].arg1 {
                        let ret_val = self.load_i32(val);
                        self.emit(&format!("  ret i32 {}", ret_val));
                    } else {
                        self.emit("  ret void");
                    }
                    self.cur().func_has_return = true;
                    self.funcs.last_mut().unwrap().needs_terminator = false;
                }
                IrOp::Print => {
                    // Print instruction (direct)
                    if let Some(val) = &instructions[i].arg1 {
                        match val {
                            Value::StringConst(s) => {
                                let str_name = self.add_string(s);
                                self.emit(&format!(
                                    "  call i32 (i8*, ...) @printf(i8* {})",
                                    str_name
                                ));
                            }
                            _ => {
                                let loaded = self.load_i32(val);
                                let fmt_name = format!("@.str.0"); // "%d\n"
                                self.emit(&format!(
                                    "  call i32 (i8*, ...) @printf(i8* {}, i32 {})",
                                    fmt_name, loaded
                                ));
                            }
                        }
                    }
                    self.funcs.last_mut().unwrap().needs_terminator = true;
                }
                IrOp::Input => {
                    // Input instruction (direct)
                    let tmp_var = format!("_input_{}", self.cur().load_counter);
                    self.cur().load_counter += 1;
                    self.emit(&format!("  %{} = alloca i32", tmp_var));
                    let fmt_in = format!("@.str.1"); // "%d"
                    self.emit(&format!(
                        "  call i32 (i8*, ...) @scanf(i8* {}, ptr %{})",
                        fmt_in, tmp_var
                    ));
                    if let Some(result) = &instructions[i].result {
                        match result {
                            Value::Temp(id) => {
                                self.emit(&format!(
                                    "  %t{} = load i32, ptr %{}",
                                    id, tmp_var
                                ));
                            }
                            Value::Var(name) => {
                                let sname = sanitize_name(name);
                                let reg = self.cur().new_temp_reg();
                                self.emit(&format!(
                                    "  {} = load i32, ptr %{}",
                                    reg, tmp_var
                                ));
                                self.emit(&format!(
                                    "  store i32 {}, ptr %{}",
                                    reg, sname
                                ));
                            }
                            _ => {}
                        }
                    }
                    self.funcs.last_mut().unwrap().needs_terminator = true;
                }
                _ => {
                    // Skip unknown instructions
                }
            }
            i += 1;
        }

        // Build final output
        let mut output = String::new();

        // String constants
        for (idx, bytes) in self.strings.iter().enumerate() {
            let len = bytes.len();
            let mut byte_strs = Vec::new();
            for b in bytes {
                byte_strs.push(format!("i8 {}", b));
            }
            output.push_str(&format!(
                "@.str.{} = private unnamed_addr constant [{} x i8] [{}]\n",
                idx,
                len,
                byte_strs.join(", ")
            ));
        }
        output.push('\n');

        // Declarations
        output.push_str(&self.declarations);
        output.push('\n');

        // Functions
        for func in &self.funcs {
            let ret_type = if func.is_void { "void" } else { "i32" };
            let params_str = if func.params.is_empty() {
                String::new()
            } else {
                func.params
                    .iter()
                    .enumerate()
                    .map(|(i, _)| format!("i32 %p_{}", i))
                    .collect::<Vec<_>>()
                    .join(", ")
            };

            output.push_str(&format!(
                "define {} @{}({}) {{\n",
                ret_type, func.name, params_str
            ));
            output.push_str("entry:\n");
            output.push_str(&func.entry_allocas);
            output.push_str(&func.body);
            output.push_str("}\n\n");
        }

        output
    }
}
