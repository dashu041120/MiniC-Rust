from dataclasses import dataclass, field


@dataclass
class Token:
    lexeme: str
    code: int
    line: int


@dataclass
class ASTNode:
    kind: str
    value: str = None
    type_name: str = None
    line: int = None
    children: list = field(default_factory=list)


class ParserError(Exception):
    pass


class Parser:
    TYPE_SET = {"int", "float", "char", "void"}
    CONST_CODES = {400, 500}

    def __init__(self, tokens):
        self.tokens = tokens
        self.pos = 0

    def parse(self):
        ast = self.parse_program()
        if self.current().lexeme != "EOF":
            tok = self.current()
            raise ParserError(f"line {tok.line}: unexpected token '{tok.lexeme}'")
        return ast

    def current(self):
        if self.pos < len(self.tokens):
            return self.tokens[self.pos]
        return Token("EOF", -1, -1)

    def peek(self, k=1):
        idx = self.pos + k
        if idx < len(self.tokens):
            return self.tokens[idx]
        return Token("EOF", -1, -1)

    def match(self, lexeme):
        return self.current().lexeme == lexeme

    def accept(self, lexeme):
        if self.match(lexeme):
            tok = self.current()
            self.pos += 1
            return tok
        return None

    def expect(self, lexeme):
        tok = self.current()
        if tok.lexeme != lexeme:
            raise ParserError(f"line {tok.line}: expect '{lexeme}', got '{tok.lexeme}'")
        self.pos += 1
        return tok

    def expect_type(self):
        tok = self.current()
        if tok.lexeme not in self.TYPE_SET:
            raise ParserError(f"line {tok.line}: expect type, got '{tok.lexeme}'")
        self.pos += 1
        return tok

    def expect_identifier(self):
        tok = self.current()
        if tok.code != 700 and tok.lexeme != "main":
            raise ParserError(f"line {tok.line}: expect identifier, got '{tok.lexeme}'")
        self.pos += 1
        return tok

    def is_type(self, tok=None):
        tok = tok or self.current()
        return tok.lexeme in self.TYPE_SET

    def is_constant(self, tok=None):
        tok = tok or self.current()
        return tok.code in self.CONST_CODES

    def is_identifier(self, tok=None):
        tok = tok or self.current()
        return tok.code == 700 or tok.lexeme == "main"

    def is_main_function_start(self):
        return (
            self.current().lexeme == "int"
            and self.peek().lexeme == "main"
            and self.peek(2).lexeme == "("
        )

    def is_function_after_type(self):
        return (
            self.is_type(self.current())
            and self.is_identifier(self.peek())
            and self.peek(2).lexeme == "("
        )

    def lookahead_after_func_header(self):
        if not self.is_function_after_type():
            return None
        i = self.pos + 2
        depth = 0
        while i < len(self.tokens):
            lex = self.tokens[i].lexeme
            if lex == "(":
                depth += 1
            elif lex == ")":
                depth -= 1
                if depth == 0:
                    if i + 1 < len(self.tokens):
                        return self.tokens[i + 1]
                    return Token("EOF", -1, -1)
            i += 1
        return None

    def parse_program(self):
        children = []
        main_count = 0
        while self.current().lexeme != "EOF":
            if self.is_main_function_start():
                children.append(self.parse_main_function())
                main_count += 1
            elif self.match("const"):
                children.extend(self.parse_const_decl())
            elif self.is_type():
                if self.is_function_after_type():
                    nxt = self.lookahead_after_func_header()
                    if nxt is None:
                        tok = self.current()
                        raise ParserError(f"line {tok.line}: invalid function header")
                    if nxt.lexeme == ";":
                        children.append(self.parse_function_decl())
                    elif nxt.lexeme == "{":
                        children.append(self.parse_function_def())
                    else:
                        raise ParserError(
                            f"line {nxt.line}: expect ';' or '{{' after function header, got '{nxt.lexeme}'"
                        )
                else:
                    children.extend(self.parse_var_decl())
            else:
                tok = self.current()
                raise ParserError(f"line {tok.line}: invalid program item '{tok.lexeme}'")
        if main_count != 1:
            raise ParserError("program must contain exactly one main function")
        return ASTNode("Program", children=children)

    def parse_main_function(self):
        type_tok = self.expect("int")
        name_tok = self.expect("main")
        self.expect("(")
        self.expect(")")
        body = self.parse_compound()
        return ASTNode(
            "FunctionDef",
            value=name_tok.lexeme,
            type_name=type_tok.lexeme,
            line=name_tok.line,
            children=[body],
        )

    def parse_function_def(self):
        type_tok = self.expect_type()
        name_tok = self.expect_identifier()
        self.expect("(")
        params = self.parse_parameter_list_opt()
        self.expect(")")
        body = self.parse_compound()
        return ASTNode(
            "FunctionDef",
            value=name_tok.lexeme,
            type_name=type_tok.lexeme,
            line=name_tok.line,
            children=params + [body],
        )

    def parse_function_decl(self):
        type_tok = self.expect_type()
        name_tok = self.expect_identifier()
        self.expect("(")
        params = self.parse_parameter_list_opt()
        self.expect(")")
        self.expect(";")
        return ASTNode(
            "FunctionDecl",
            value=name_tok.lexeme,
            type_name=type_tok.lexeme,
            line=name_tok.line,
            children=params,
        )

    def parse_parameter_list_opt(self):
        if self.match(")"):
            return []
        return self.parse_parameter_list()

    def parse_parameter_list(self):
        params = [self.parse_parameter()]
        while self.accept(","):
            params.append(self.parse_parameter())
        return params

    def parse_parameter(self):
        type_tok = self.expect_type()
        name_tok = self.expect_identifier()
        while self.accept("["):
            if not self.match("]"):
                if self.is_constant(self.current()) or self.is_identifier(self.current()):
                    self.pos += 1
                else:
                    tok = self.current()
                    raise ParserError(f"line {tok.line}: invalid array size near '{tok.lexeme}'")
            self.expect("]")
        return ASTNode(
            "Param",
            value=name_tok.lexeme,
            type_name=type_tok.lexeme,
            line=name_tok.line,
        )

    def parse_const_decl(self):
        self.expect("const")
        type_tok = self.expect_type()
        nodes = [self.parse_const_init_declarator(type_tok.lexeme)]
        while self.accept(","):
            nodes.append(self.parse_const_init_declarator(type_tok.lexeme))
        self.expect(";")
        return nodes

    def parse_const_init_declarator(self, type_name):
        name_tok = self.expect_identifier()
        while self.accept("["):
            if not self.match("]"):
                if self.is_constant(self.current()) or self.is_identifier(self.current()):
                    self.pos += 1
                else:
                    tok = self.current()
                    raise ParserError(f"line {tok.line}: invalid array size near '{tok.lexeme}'")
            self.expect("]")
        self.expect("=")
        expr = self.parse_expr()
        return ASTNode(
            "ConstDecl",
            value=name_tok.lexeme,
            type_name=type_name,
            line=name_tok.line,
            children=[expr],
        )

    def parse_var_decl(self):
        type_tok = self.expect_type()
        nodes = [self.parse_variable_declarator(type_tok.lexeme)]
        while self.accept(","):
            nodes.append(self.parse_variable_declarator(type_tok.lexeme))
        self.expect(";")
        return nodes

    def parse_variable_declarator(self, type_name):
        name_tok = self.expect_identifier()
        node = ASTNode(
            "VarDecl",
            value=name_tok.lexeme,
            type_name=type_name,
            line=name_tok.line,
        )

        while self.accept("["):
            if not self.match("]"):
                if self.is_constant(self.current()) or self.is_identifier(self.current()):
                    self.pos += 1
                else:
                    tok = self.current()
                    raise ParserError(f"line {tok.line}: invalid array size near '{tok.lexeme}'")
            self.expect("]")

        if self.accept("="):
            node.children.append(self.parse_expr())
        return node

    def parse_compound(self):
        self.expect("{")
        children = []
        while not self.match("}"):
            stmt = self.parse_statement()
            if isinstance(stmt, list):
                children.extend(stmt)
            else:
                children.append(stmt)
        self.expect("}")
        return ASTNode("Compound", children=children)

    def parse_statement(self):
        if self.match(";"):
            return self.parse_empty_expr_stmt()
        if self.match("const"):
            return self.parse_const_decl()
        if self.is_type():
            return self.parse_var_decl()
        if self.match("{"):
            return self.parse_compound()
        if self.match("if"):
            return self.parse_if_stmt()
        if self.match("while"):
            return self.parse_while_stmt()
        if self.match("do"):
            return self.parse_do_while_stmt()
        if self.match("for"):
            return self.parse_for_stmt()
        if self.match("continue"):
            return self.parse_continue_stmt()
        if self.match("break"):
            return self.parse_break_stmt()
        if self.match("return"):
            return self.parse_return_stmt()
        return self.parse_expr_stmt()

    def parse_empty_expr_stmt(self):
        self.expect(";")
        return ASTNode("ExprStmt")

    def parse_if_stmt(self):
        tok = self.expect("if")
        self.expect("(")
        cond = self.parse_expr()
        self.expect(")")
        then_stmt = self.parse_statement()
        children = [cond, then_stmt]
        if self.accept("else"):
            children.append(self.parse_statement())
        return ASTNode("IfStmt", line=tok.line, children=children)

    def parse_while_stmt(self):
        tok = self.expect("while")
        self.expect("(")
        cond = self.parse_expr()
        self.expect(")")
        body = self.parse_statement()
        return ASTNode("WhileStmt", line=tok.line, children=[cond, body])

    def parse_do_while_stmt(self):
        tok = self.expect("do")
        body = self.parse_statement()
        self.expect("while")
        self.expect("(")
        cond = self.parse_expr()
        self.expect(")")
        self.expect(";")
        return ASTNode("DoWhileStmt", line=tok.line, children=[body, cond])

    def parse_for_stmt(self):
        tok = self.expect("for")
        self.expect("(")

        init = None
        if not self.match(";"):
            init = self.parse_expr()
        self.expect(";")

        cond = None
        if not self.match(";"):
            cond = self.parse_expr()
        self.expect(";")

        step = None
        if not self.match(")"):
            step = self.parse_expr()
        self.expect(")")

        body = self.parse_statement()

        children = []
        if init is not None:
            children.append(init)
        if cond is not None:
            children.append(cond)
        if step is not None:
            children.append(step)
        children.append(body)
        return ASTNode("ForStmt", line=tok.line, children=children)

    def parse_continue_stmt(self):
        tok = self.expect("continue")
        self.expect(";")
        return ASTNode("ContinueStmt", line=tok.line)

    def parse_break_stmt(self):
        tok = self.expect("break")
        self.expect(";")
        return ASTNode("BreakStmt", line=tok.line)

    def parse_return_stmt(self):
        tok = self.expect("return")
        children = []
        if not self.match(";"):
            children.append(self.parse_expr())
        self.expect(";")
        return ASTNode("ReturnStmt", line=tok.line, children=children)

    def parse_expr_stmt(self):
        expr = self.parse_expr()
        self.expect(";")
        return ASTNode("ExprStmt", children=[expr])

    def parse_expr(self):
        return self.parse_assignment()

    def parse_assignment(self):
        if self.is_identifier(self.current()) and self.peek().lexeme == "=":
            id_tok = self.expect_identifier()
            eq_tok = self.expect("=")
            right = self.parse_assignment()
            return ASTNode(
                "Op",
                value="=",
                line=eq_tok.line,
                children=[self.make_leaf(id_tok), right],
            )
        return self.parse_logical_or()

    def parse_logical_or(self):
        node = self.parse_logical_and()
        while self.accept("||"):
            op_tok = self.tokens[self.pos - 1]
            right = self.parse_logical_and()
            node = ASTNode("Op", value="||", line=op_tok.line, children=[node, right])
        return node

    def parse_logical_and(self):
        node = self.parse_equality()
        while self.accept("&&"):
            op_tok = self.tokens[self.pos - 1]
            right = self.parse_equality()
            node = ASTNode("Op", value="&&", line=op_tok.line, children=[node, right])
        return node

    def parse_equality(self):
        node = self.parse_relational()
        while self.current().lexeme in {"==", "!="}:
            op_tok = self.current()
            self.pos += 1
            right = self.parse_relational()
            node = ASTNode("Op", value=op_tok.lexeme, line=op_tok.line, children=[node, right])
        return node

    def parse_relational(self):
        node = self.parse_arithmetic()
        while self.current().lexeme in {">", "<", ">=", "<="}:
            op_tok = self.current()
            self.pos += 1
            right = self.parse_arithmetic()
            node = ASTNode("Op", value=op_tok.lexeme, line=op_tok.line, children=[node, right])
        return node

    def parse_arithmetic(self):
        node = self.parse_term()
        while self.current().lexeme in {"+", "-"}:
            op_tok = self.current()
            self.pos += 1
            right = self.parse_term()
            node = ASTNode("Op", value=op_tok.lexeme, line=op_tok.line, children=[node, right])
        return node

    def parse_term(self):
        node = self.parse_unary()
        while self.current().lexeme in {"*", "/"}:
            op_tok = self.current()
            self.pos += 1
            right = self.parse_unary()
            node = ASTNode("Op", value=op_tok.lexeme, line=op_tok.line, children=[node, right])
        return node

    def parse_unary(self):
        if self.accept("!"):
            op_tok = self.tokens[self.pos - 1]
            child = self.parse_unary()
            return ASTNode("Op", value="!", line=op_tok.line, children=[child])
        if self.accept("+"):
            return self.parse_unary()
        if self.accept("-"):
            op_tok = self.tokens[self.pos - 1]
            child = self.parse_unary()
            zero = ASTNode("Leaf", value="0", line=op_tok.line)
            return ASTNode("Op", value="-", line=op_tok.line, children=[zero, child])
        return self.parse_primary()

    def parse_primary(self):
        if self.match("("):
            self.expect("(")
            node = self.parse_expr()
            self.expect(")")
            return node

        if self.is_identifier(self.current()) and self.peek().lexeme == "(":
            return self.parse_call()

        if self.is_identifier(self.current()):
            tok = self.expect_identifier()
            return self.make_leaf(tok)

        if self.is_constant(self.current()):
            tok = self.current()
            self.pos += 1
            return self.make_leaf(tok)

        tok = self.current()
        raise ParserError(f"line {tok.line}: invalid expression near '{tok.lexeme}'")

    def parse_call(self):
        name_tok = self.expect_identifier()
        self.expect("(")
        args = []
        if not self.match(")"):
            args.append(self.parse_expr())
            while self.accept(","):
                args.append(self.parse_expr())
        self.expect(")")
        return ASTNode("Call", value=name_tok.lexeme, line=name_tok.line, children=args)

    def make_leaf(self, tok):
        return ASTNode("Leaf", value=tok.lexeme, line=tok.line)


def node_label(node: ASTNode):
    if node.kind == "Program":
        return "Program"
    if node.kind == "FunctionDef":
        return f"FunctionDef({node.type_name} {node.value})[{node.line}]"
    if node.kind == "FunctionDecl":
        return f"FunctionDecl({node.type_name} {node.value})[{node.line}]"
    if node.kind == "Param":
        return f"Param({node.type_name} {node.value})[{node.line}]"
    if node.kind == "ConstDecl":
        return f"ConstDecl({node.type_name} {node.value})[{node.line}]"
    if node.kind == "VarDecl":
        return f"VarDecl({node.type_name} {node.value})[{node.line}]"
    if node.kind == "Compound":
        return "Compound"
    if node.kind == "IfStmt":
        return "IfStmt"
    if node.kind == "WhileStmt":
        return "WhileStmt"
    if node.kind == "ForStmt":
        return "ForStmt"
    if node.kind == "DoWhileStmt":
        return "DoWhileStmt"
    if node.kind == "ContinueStmt":
        return f"ContinueStmt[{node.line}]"
    if node.kind == "BreakStmt":
        return f"BreakStmt[{node.line}]"
    if node.kind == "ReturnStmt":
        return f"ReturnStmt[{node.line}]"
    if node.kind == "ExprStmt":
        return "ExprStmt"
    if node.kind == "Call":
        return f"Call({node.value})[{node.line}]"
    if node.kind == "Op":
        return f"{node.value}[{node.line}]"
    if node.kind == "Leaf":
        return f"{node.value}[{node.line}]"
    return node.kind


def print_ast(node, indent=0, file=None):
    print("  " * indent + node_label(node), file=file)
    for child in node.children:
        print_ast(child, indent + 1, file=file)


if __name__ == '__main__':
    tokens = []
    with open('input.txt', 'r', encoding='utf-8') as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            t = line.split()
            if len(t) < 3:
                continue
            tokens.append(Token(t[0].strip(), int(t[1].strip()), int(t[2].strip())))

    parser = Parser(tokens)
    ast = parser.parse()

    with open('output.txt', 'w', encoding='utf-8') as f:
        print_ast(ast, file=f)

