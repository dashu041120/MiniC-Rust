from dataclasses import dataclass
from typing import List, Set

@dataclass
class Token:
    lexeme: str
    typeCode: str
    line: int

@dataclass
class Error:
    line: int
    code: int
    
    def __lt__(self, other):
        return self.line < other.line
    
    def __eq__(self, other):
        return self.line == other.line
    
    def __hash__(self):
        return hash(self.line)

class ErrorHandler:
    def __init__(self):
        self.errors: Set[Error] = set()
        self.lastTokenLine: int = 1
    
    def report(self, line: int, code: int):
        # 检查该行是否已经报过错（每行最多一个错误）
        for e in self.errors:
            if e.line == line:
                return
        self.errors.add(Error(line, code))
    
    def output(self, filename: str = "output.txt"):
        with open(filename, 'w') as fout:
            for e in sorted(self.errors):
                fout.write(f"{e.line} {e.code}\n")

class Parser:
    def __init__(self, tokens: List[Token], err: ErrorHandler):
        self.tokens = tokens
        self.pos = 0
        self.err = err
    
    def advance(self) -> Token:
        if not self.isAtEnd():
            self.err.lastTokenLine = self.tokens[self.pos].line
            self.pos += 1
            return self.tokens[self.pos - 1]
        return self.tokens[-1]
    
    def peek(self) -> Token:
        return self.tokens[-1] if self.isAtEnd() else self.tokens[self.pos]
    
    def prev(self) -> Token:
        return self.tokens[self.pos - 1]
    
    def isAtEnd(self) -> bool:
        return self.pos >= len(self.tokens)
    
    def match(self, s: str) -> bool:
        if not self.isAtEnd() and self.tokens[self.pos].lexeme == s:
            self.advance()
            return True
        return False
    
    def expect(self, s: str, errorCode: int) -> bool:
        if self.match(s):
            return True
        self.err.report(self.err.lastTokenLine, errorCode)
        return False
    
    def parse(self):
        while not self.isAtEnd():
            # 顶层结构识别
            if self.peek().lexeme == "}":
                self.err.report(self.peek().line, 203)
                self.advance()
                continue
            self.parseUnit()
    
    def parseUnit(self):
        save = self.pos
        isConst = self.match("const")
        self.advance()  # type
        name = self.peek()
        if name.lexeme not in [";", "(", ",", "="]:
            self.advance()  # name
        
        if self.peek().lexeme == "(":
            self.pos = save
            self.parseFunction()
        else:
            self.pos = save
            self.parseDecl()
    
    def parseDecl(self):
        isConst = self.match("const")
        type_token = self.advance().lexeme
        
        if self.peek().lexeme == ";":
            self.err.report(self.peek().line, 201)  # int ;
        
        while True:
            if self.peek().lexeme in [",", ";"]:
                # 已经处理过201或这是逗号后的缺失
                pass
            elif self.peek().typeCode != "700":  # 假设700是标识符
                # 报错但继续
                pass
            else:
                self.advance()  # identifier
            
            if self.match("="):
                self.parseExpr()
            
            if not self.match(","):
                break
        
        self.expect(";", 202)
    
    def parseFunction(self):
        self.advance()  # type
        self.advance()  # name
        if not self.match("("):
            self.err.report(self.err.lastTokenLine, 207)
        
        if self.peek().lexeme != ")":
            while True:
                self.advance()  # pType
                if self.peek().typeCode == "700":
                    self.advance()  # pName
                else:
                    self.err.report(self.err.lastTokenLine, 201)
                if not self.match(","):
                    break
        
        self.expect(")", 208)
        
        if self.peek().lexeme == "{":
            self.parseCompound()
        elif self.match(";"):
            pass  # declaration
        else:
            self.err.report(self.err.lastTokenLine, 204)
            self.parseStmt()  # 尝试解析单条语句
    
    def parseCompound(self):
        startLine = self.peek().line
        if not self.expect("{", 204):
            return
        
        while not self.isAtEnd() and self.peek().lexeme != "}":
            self.parseStmt()
        
        if self.isAtEnd() and self.prev().lexeme != "}":
            self.err.report(self.err.lastTokenLine, 205)
        else:
            self.expect("}", 205)
    
    def parseStmt(self):
        lx = self.peek().lexeme
        
        if lx == "{":
            self.parseCompound()
        elif lx == "if":
            self.advance()
            if not self.match("("):
                self.err.report(self.err.lastTokenLine, 207)
            self.parseExpr()
            self.expect(")", 208)
            self.parseStmt()
            if self.match("else"):
                self.parseStmt()
        elif lx == "while":
            self.advance()
            if not self.match("("):
                self.err.report(self.err.lastTokenLine, 207)
            self.parseExpr()
            self.expect(")", 208)
            self.parseStmt()
        elif lx == "do":
            self.advance()
            self.parseStmt()
            if not self.match("while"):
                self.err.report(self.err.lastTokenLine, 212)
            if not self.match("("):
                self.err.report(self.err.lastTokenLine, 207)
            self.parseExpr()
            self.expect(")", 208)
            self.expect(";", 202)
        elif lx == "return":
            self.advance()
            if self.peek().lexeme != ";":
                self.parseExpr()
            self.expect(";", 202)
        elif lx in ["int", "const", "char", "void"]:
            self.parseDecl()
        elif lx == "}":
            # 这种通常由 parseCompound 处理，如果在这里出现说明多余
            self.err.report(self.peek().line, 203)
            self.advance()
        else:
            if lx != ";":
                self.parseExpr()
            self.expect(";", 202)
    
    # 简单的表达式解析，带错误检测
    def parseExpr(self):
        self.parseAssign()
    
    def parseAssign(self):
        leftSide = self.peek()
        
        # 简单逻辑：如果当前是标识符，可能是一个赋值
        # 这里简化处理，实际需要看左值属性
        self.parseBinary(0)
        
        if self.peek().lexeme == "=":
            if leftSide.typeCode != "700":  # 只有标识符能被赋值
                self.err.report(leftSide.line, 210)
            self.advance()
            self.parseAssign()
    
    # 处理二元运算及211错误
    def parseBinary(self, priority: int):
        self.parseUnary()
        while self.isBinaryOp(self.peek().lexeme):
            self.advance()  # op
            if self.peek().lexeme in [";", ")", "}"]:
                self.err.report(self.err.lastTokenLine, 211)
            else:
                self.parseUnary()
    
    def isBinaryOp(self, s: str) -> bool:
        ops = {"+", "-", "*", "/", "&&", "||", "==", "!=", ">", "<", ">=", "<="}
        return s in ops
    
    def parseUnary(self):
        if self.peek().lexeme in ["!", "-"]:
            self.advance()
            self.parseUnary()
        else:
            self.parsePrimary()
    
    def parsePrimary(self):
        if self.match("("):
            self.parseExpr()
            if self.peek().lexeme == "}":
                self.err.report(self.err.lastTokenLine, 208)  # 括号不匹配
            else:
                self.expect(")", 208)
        elif self.peek().typeCode == "700":  # ID
            id_token = self.advance()
            if self.match("("):  # Call
                if self.peek().lexeme != ")":
                    while True:
                        self.parseExpr()
                        if not self.match(","):
                            break
                self.expect(")", 208)
        elif self.peek().typeCode == "400":  # Constant
            self.advance()
        elif self.peek().lexeme == ")":
            # 孤立的右括号
            self.err.report(self.peek().line, 206)
            self.advance()


def main():
    tokens = []
    with open("input.txt", 'r') as fin:
        for line in fin:
            parts = line.strip().split()
            if len(parts) >= 3:
                lex = parts[0]
                code = parts[1]
                ln = int(parts[2])
                tokens.append(Token(lex, code, ln))
    
    errHandler = ErrorHandler()
    parser = Parser(tokens, errHandler)
    parser.parse()
    errHandler.output()


if __name__ == "__main__":
    main()

