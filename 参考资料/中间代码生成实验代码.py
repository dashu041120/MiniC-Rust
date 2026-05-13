# -*- coding: utf-8 -*-

from dataclasses import dataclass
from typing import List, Optional, Any


# =========================
# Lexer
# =========================

@dataclass
class Token:
    kind: str
    value: str
    pos: int


class Lexer:
    KEYWORDS = {
        'const', 'int', 'float', 'char', 'void',
        'if', 'else', 'while', 'do', 'for',
        'break', 'continue', 'return'
    }

    TWO_CHAR_OPS = {'==', '!=', '>=', '<=', '&&', '||'}

    def __init__(self, text: str):
        self.text = text
        self.n = len(text)
        self.i = 0

    def peek(self, k=0):
        j = self.i + k
        if j >= self.n:
            return ''
        return self.text[j]

    def advance(self, k=1):
        self.i += k

    def skip_ws_and_comments(self):
        while self.i < self.n:
            c = self.peek()
            if c.isspace():
                self.advance()
                continue
            if c == '/' and self.peek(1) == '/':
                self.advance(2)
                while self.i < self.n and self.peek() != '\n':
                    self.advance()
                continue
            if c == '/' and self.peek(1) == '*':
                self.advance(2)
                while self.i < self.n and not (self.peek() == '*' and self.peek(1) == '/'):
                    self.advance()
                if self.i < self.n:
                    self.advance(2)
                continue
            break

    def read_identifier(self):
        st = self.i
        while self.i < self.n and (self.peek().isalnum() or self.peek() == '_'):
            self.advance()
        s = self.text[st:self.i]
        if s in self.KEYWORDS:
            return Token(s, s, st)
        return Token('ID', s, st)

    def read_number(self):
        st = self.i
        while self.i < self.n and self.peek().isdigit():
            self.advance()
        if self.i < self.n and self.peek() == '.':
            self.advance()
            while self.i < self.n and self.peek().isdigit():
                self.advance()
        return Token('NUM', self.text[st:self.i], st)

    def read_char(self):
        st = self.i
        self.advance()  # '
        if self.peek() == '\\':
            self.advance()
            ch = self.peek()
            self.advance()
            mapping = {'n': 'n', 't': 't', '\\': '\\', "'": "'"}
            val = mapping.get(ch, ch)
        else:
            val = self.peek()
            self.advance()
        if self.peek() != "'":
            raise SyntaxError(f"非法字符常量位置 {st}")
        self.advance()
        return Token('CHAR', val, st)

    def tokenize(self):
        tokens = []
        while True:
            self.skip_ws_and_comments()
            if self.i >= self.n:
                tokens.append(Token('EOF', 'EOF', self.i))
                break

            c = self.peek()
            st = self.i

            if c.isalpha() or c == '_':
                tokens.append(self.read_identifier())
                continue

            if c.isdigit():
                tokens.append(self.read_number())
                continue

            if c == "'":
                tokens.append(self.read_char())
                continue

            two = self.text[self.i:self.i + 2]
            if two in self.TWO_CHAR_OPS:
                tokens.append(Token(two, two, st))
                self.advance(2)
                continue

            if c in '+-*/=;(),{}<>!,':
                tokens.append(Token(c, c, st))
                self.advance()
                continue

            raise SyntaxError(f"无法识别字符: {c} at {st}")

        return tokens


# =========================
# Parser
# =========================

class Parser:
    TYPE_SET = {'int', 'float', 'char', 'void'}

    def __init__(self, tokens: List[Token]):
        self.tokens = tokens
        self.i = 0

    def cur(self):
        return self.tokens[self.i]

    def peek(self, k=1):
        j = self.i + k
        if j >= len(self.tokens):
            return self.tokens[-1]
        return self.tokens[j]

    def accept(self, val=None, kind=None):
        tok = self.cur()
        if val is not None and tok.value != val:
            return None
        if kind is not None and tok.kind != kind:
            return None
        self.i += 1
        return tok

    def expect(self, val=None, kind=None):
        tok = self.cur()
        if val is not None and tok.value != val:
            raise SyntaxError(f"期望 {val}, 实际 {tok.value} at {tok.pos}")
        if kind is not None and tok.kind != kind:
            raise SyntaxError(f"期望 kind={kind}, 实际 {tok.kind} at {tok.pos}")
        self.i += 1
        return tok

    def starts_decl(self):
        return self.cur().value == 'const' or self.cur().value in self.TYPE_SET

    def parse_program(self):
        items = []
        while self.cur().kind != 'EOF':
            items.append(self.parse_top_level())
        return {'kind': 'program', 'items': items}

    def parse_type(self):
        tok = self.cur()
        if tok.value not in self.TYPE_SET:
            raise SyntaxError(f"期望类型, 实际 {tok.value} at {tok.pos}")
        self.i += 1
        return tok.value

    def parse_top_level(self):
        is_const = False
        if self.accept('const'):
            is_const = True

        typ = self.parse_type()
        name = self.expect(kind='ID').value

        if self.accept('('):
            params = self.parse_params()
            self.expect(')')
            if self.accept(';'):
                return {
                    'kind': 'proto',
                    'const': is_const,
                    'type': typ,
                    'name': name,
                    'params': params
                }
            body = self.parse_block()
            return {
                'kind': 'func',
                'const': is_const,
                'type': typ,
                'name': name,
                'params': params,
                'body': body
            }

        decls = self.parse_decl_rest(name)
        self.expect(';')
        return {
            'kind': 'decl',
            'const': is_const,
            'type': typ,
            'decls': decls
        }

    def parse_params(self):
        params = []
        if self.cur().value == ')':
            return params
        if self.cur().value == 'void' and self.peek().value == ')':
            self.expect('void')
            return params

        while True:
            if self.accept('const'):
                pass
            typ = self.parse_type()
            name = self.expect(kind='ID').value
            params.append((typ, name))
            if not self.accept(','):
                break
        return params

    def parse_decl_rest(self, first_name):
        decls = []
        init = None
        if self.accept('='):
            init = self.parse_expression()
        decls.append((first_name, init))

        while self.accept(','):
            name = self.expect(kind='ID').value
            init = None
            if self.accept('='):
                init = self.parse_expression()
            decls.append((name, init))
        return decls

    def parse_block(self):
        self.expect('{')
        items = []
        while self.cur().value != '}':
            if self.starts_decl():
                items.append(self.parse_decl_stmt())
            else:
                items.append(self.parse_stmt())
        self.expect('}')
        return {'kind': 'block', 'items': items}

    def parse_decl_stmt(self):
        is_const = False
        if self.accept('const'):
            is_const = True
        typ = self.parse_type()
        name = self.expect(kind='ID').value
        decls = self.parse_decl_rest(name)
        self.expect(';')
        return {
            'kind': 'decl',
            'const': is_const,
            'type': typ,
            'decls': decls
        }

    def parse_stmt(self):
        if self.cur().value == '{':
            return self.parse_block()

        if self.accept('if'):
            self.expect('(')
            cond = self.parse_expression()
            self.expect(')')
            then_stmt = self.parse_stmt()
            else_stmt = None
            if self.accept('else'):
                else_stmt = self.parse_stmt()
            return {
                'kind': 'if',
                'cond': cond,
                'then': then_stmt,
                'else': else_stmt
            }

        if self.accept('while'):
            self.expect('(')
            cond = self.parse_expression()
            self.expect(')')
            body = self.parse_stmt()
            return {'kind': 'while', 'cond': cond, 'body': body}

        if self.accept('do'):
            body = self.parse_stmt()
            self.expect('while')
            self.expect('(')
            cond = self.parse_expression()
            self.expect(')')
            self.expect(';')
            return {'kind': 'do_while', 'body': body, 'cond': cond}

        if self.accept('for'):
            self.expect('(')
            init = None
            cond = None
            step = None
            if self.cur().value != ';':
                init = self.parse_expression()
            self.expect(';')
            if self.cur().value != ';':
                cond = self.parse_expression()
            self.expect(';')
            if self.cur().value != ')':
                step = self.parse_expression()
            self.expect(')')
            body = self.parse_stmt()
            return {'kind': 'for', 'init': init, 'cond': cond, 'step': step, 'body': body}

        if self.accept('break'):
            self.expect(';')
            return {'kind': 'break'}

        if self.accept('continue'):
            self.expect(';')
            return {'kind': 'continue'}

        if self.accept('return'):
            expr = None
            if self.cur().value != ';':
                expr = self.parse_expression()
            self.expect(';')
            return {'kind': 'return', 'expr': expr}

        if self.accept(';'):
            return {'kind': 'empty'}

        expr = self.parse_expression()
        self.expect(';')
        return {'kind': 'expr', 'expr': expr}

    def parse_expression(self):
        return self.parse_assignment()

    def parse_assignment(self):
        node = self.parse_logical_or()
        if self.accept('='):
            rhs = self.parse_assignment()
            if node['kind'] != 'var':
                raise SyntaxError("赋值左侧必须是变量")
            return {'kind': 'assign', 'target': node, 'value': rhs}
        return node

    def parse_logical_or(self):
        node = self.parse_logical_and()
        while self.accept('||'):
            right = self.parse_logical_and()
            node = {'kind': 'binary', 'op': '||', 'left': node, 'right': right}
        return node

    def parse_logical_and(self):
        node = self.parse_equality()
        while self.accept('&&'):
            right = self.parse_equality()
            node = {'kind': 'binary', 'op': '&&', 'left': node, 'right': right}
        return node

    def parse_equality(self):
        node = self.parse_relational()
        while True:
            if self.accept('=='):
                right = self.parse_relational()
                node = {'kind': 'binary', 'op': '==', 'left': node, 'right': right}
            elif self.accept('!='):
                right = self.parse_relational()
                node = {'kind': 'binary', 'op': '!=', 'left': node, 'right': right}
            else:
                break
        return node

    def parse_relational(self):
        node = self.parse_additive()
        while True:
            if self.accept('<'):
                right = self.parse_additive()
                node = {'kind': 'binary', 'op': '<', 'left': node, 'right': right}
            elif self.accept('>'):
                right = self.parse_additive()
                node = {'kind': 'binary', 'op': '>', 'left': node, 'right': right}
            elif self.accept('<='):
                right = self.parse_additive()
                node = {'kind': 'binary', 'op': '<=', 'left': node, 'right': right}
            elif self.accept('>='):
                right = self.parse_additive()
                node = {'kind': 'binary', 'op': '>=', 'left': node, 'right': right}
            else:
                break
        return node

    def parse_additive(self):
        node = self.parse_multiplicative()
        while True:
            if self.accept('+'):
                right = self.parse_multiplicative()
                node = {'kind': 'binary', 'op': '+', 'left': node, 'right': right}
            elif self.accept('-'):
                right = self.parse_multiplicative()
                node = {'kind': 'binary', 'op': '-', 'left': node, 'right': right}
            else:
                break
        return node

    def parse_multiplicative(self):
        node = self.parse_unary()
        while True:
            if self.accept('*'):
                right = self.parse_unary()
                node = {'kind': 'binary', 'op': '*', 'left': node, 'right': right}
            elif self.accept('/'):
                right = self.parse_unary()
                node = {'kind': 'binary', 'op': '/', 'left': node, 'right': right}
            else:
                break
        return node

    def parse_unary(self):
        if self.accept('!'):
            expr = self.parse_unary()
            return {'kind': 'unary', 'op': '!', 'expr': expr}
        if self.accept('-'):
            expr = self.parse_unary()
            return {'kind': 'unary', 'op': '-', 'expr': expr}
        if self.accept('+'):
            return self.parse_unary()
        return self.parse_primary()

    def parse_primary(self):
        if self.accept('('):
            node = self.parse_expression()
            self.expect(')')
            return node

        tok = self.cur()
        if tok.kind == 'NUM':
            self.i += 1
            return {'kind': 'lit', 'value': tok.value}

        if tok.kind == 'CHAR':
            self.i += 1
            return {'kind': 'lit', 'value': tok.value}

        if tok.kind == 'ID':
            self.i += 1
            name = tok.value
            if self.accept('('):
                args = []
                if self.cur().value != ')':
                    while True:
                        args.append(self.parse_expression())
                        if not self.accept(','):
                            break
                self.expect(')')
                return {'kind': 'call', 'name': name, 'args': args}
            return {'kind': 'var', 'name': name}

        raise SyntaxError(f"非法主表达式: {tok.value} at {tok.pos}")


# =========================
# IR Generator
# =========================

class IRGenerator:
    REL_OPS = {'<', '>', '<=', '>=', '==', '!='}

    def __init__(self):
        self.quads = []
        self.temp_id = 0
        self.label_id = 0
        self.labels = {}
        self.loop_stack = []

    def nextquad(self):
        return len(self.quads)

    def new_temp(self):
        self.temp_id += 1
        return f"t{self.temp_id}"

    def new_label(self):
        self.label_id += 1
        return f"L{self.label_id}"

    def mark(self, label):
        self.labels[label] = self.nextquad()

    def emit(self, op, arg1='_', arg2='_', result='_'):
        self.quads.append([op, arg1, arg2, result])
        return len(self.quads) - 1

    def patch_labels(self):
        for q in self.quads:
            for idx in [1, 2, 3]:
                v = q[idx]
                if isinstance(v, str) and v in self.labels:
                    q[idx] = self.labels[v]

    def gen_program(self, node):
        for item in node['items']:
            self.gen_top(item)
        self.patch_labels()

    def gen_top(self, node):
        if node['kind'] == 'decl':
            self.gen_decl(node)
        elif node['kind'] == 'proto':
            pass
        elif node['kind'] == 'func':
            self.gen_func(node)

    def gen_func(self, node):
        self.emit(node['name'], '_', '_', '_')
        self.gen_block(node['body'])

        if not self.quads or self.quads[-1][0] != 'ret':
            self.emit('ret', '_', '_', '_')

        if node['name'] == 'main':
            self.emit('sys', '_', '_', '_')

    def gen_block(self, node):
        for item in node['items']:
            if item['kind'] == 'decl':
                self.gen_decl(item)
            else:
                self.gen_stmt(item)

    def gen_decl(self, node):
        for name, init in node['decls']:
            if init is not None:
                v = self.gen_expr(init)
                self.emit('=', v, '_', name)

    def gen_stmt(self, node):
        kind = node['kind']

        if kind == 'block':
            self.gen_block(node)
            return

        if kind == 'expr':
            self.gen_expr(node['expr'])
            return

        if kind == 'empty':
            return

        if kind == 'return':
            if node['expr'] is None:
                self.emit('ret', '_', '_', '_')
            else:
                v = self.gen_expr(node['expr'])
                self.emit('ret', '_', '_', v)
            return

        if kind == 'break':
            self.emit('J', '_', '_', self.loop_stack[-1]['break'])
            return

        if kind == 'continue':
            self.emit('J', '_', '_', self.loop_stack[-1]['continue'])
            return

        if kind == 'if':
            self.gen_if(node)
            return

        if kind == 'while':
            self.gen_while(node)
            return

        if kind == 'do_while':
            self.gen_do_while(node)
            return

        if kind == 'for':
            self.gen_for(node)
            return

        raise ValueError(f"未知语句类型: {kind}")

    def gen_if(self, node):
        if node['else'] is None:
            then_label = self.new_label()
            after_label = self.new_label()
            self.gen_cond(node['cond'], then_label, after_label)
            self.mark(then_label)
            self.gen_stmt(node['then'])
            self.mark(after_label)
        else:
            then_label = self.new_label()
            else_label = self.new_label()
            after_label = self.new_label()
            self.gen_cond(node['cond'], then_label, else_label)
            self.mark(then_label)
            self.gen_stmt(node['then'])
            self.emit('J', '_', '_', after_label)
            self.mark(else_label)
            self.gen_stmt(node['else'])
            self.mark(after_label)

    def gen_while(self, node):
        cond_label = self.new_label()
        body_label = self.new_label()
        after_label = self.new_label()

        self.mark(cond_label)
        self.gen_cond(node['cond'], body_label, after_label)

        self.mark(body_label)
        self.loop_stack.append({'break': after_label, 'continue': cond_label})
        self.gen_stmt(node['body'])
        self.loop_stack.pop()
        self.emit('J', '_', '_', cond_label)

        self.mark(after_label)

    def gen_do_while(self, node):
        body_label = self.new_label()
        cond_label = self.new_label()
        after_label = self.new_label()

        self.mark(body_label)
        self.loop_stack.append({'break': after_label, 'continue': cond_label})
        self.gen_stmt(node['body'])
        self.loop_stack.pop()

        self.mark(cond_label)
        self.gen_cond(node['cond'], body_label, after_label)
        self.mark(after_label)

    def gen_for(self, node):
        if node['init'] is not None:
            self.gen_expr(node['init'])

        cond_label = self.new_label()
        step_label = self.new_label()
        body_label = self.new_label()
        after_label = self.new_label()

        self.mark(cond_label)
        if node['cond'] is not None:
            self.gen_cond(node['cond'], body_label, after_label)
        else:
            self.emit('J', '_', '_', body_label)

        self.mark(step_label)
        if node['step'] is not None:
            self.gen_expr(node['step'])
        self.emit('J', '_', '_', cond_label)

        self.mark(body_label)
        self.loop_stack.append({'break': after_label, 'continue': step_label})
        self.gen_stmt(node['body'])
        self.loop_stack.pop()
        self.emit('J', '_', '_', step_label)

        self.mark(after_label)

    def gen_cond(self, node, true_label, false_label):
        if node['kind'] == 'unary' and node['op'] == '!':
            self.gen_cond(node['expr'], false_label, true_label)
            return

        if node['kind'] == 'binary' and node['op'] == '&&':
            mid = self.new_label()
            self.gen_cond(node['left'], mid, false_label)
            self.mark(mid)
            self.gen_cond(node['right'], true_label, false_label)
            return

        if node['kind'] == 'binary' and node['op'] == '||':
            mid = self.new_label()
            self.gen_cond(node['left'], true_label, mid)
            self.mark(mid)
            self.gen_cond(node['right'], true_label, false_label)
            return

        if node['kind'] == 'binary' and node['op'] in self.REL_OPS:
            a = self.gen_expr(node['left'])
            b = self.gen_expr(node['right'])
            self.emit('J' + node['op'], a, b, true_label)
            self.emit('J', '_', '_', false_label)
            return

        v = self.gen_expr(node)
        self.emit('J!=', v, '0', true_label)
        self.emit('J', '_', '_', false_label)

    def gen_expr(self, node):
        kind = node['kind']

        if kind == 'lit':
            return node['value']

        if kind == 'var':
            return node['name']

        if kind == 'assign':
            rhs = self.gen_expr(node['value'])
            name = node['target']['name']
            self.emit('=', rhs, '_', name)
            return name

        if kind == 'call':
            for arg in node['args']:
                v = self.gen_expr(arg)
                self.emit('para', v, '_', '_')
            t = self.new_temp()
            self.emit('call', node['name'], '_', t)
            return t

        if kind == 'unary':
            v = self.gen_expr(node['expr'])
            t = self.new_temp()
            if node['op'] == '!':
                self.emit('!', v, '_', t)
            elif node['op'] == '-':
                self.emit('-', '0', v, t)
            else:
                raise ValueError(f"未知一元运算符: {node['op']}")
            return t

        if kind == 'binary':
            a = self.gen_expr(node['left'])
            b = self.gen_expr(node['right'])
            t = self.new_temp()
            self.emit(node['op'], a, b, t)
            return t

        raise ValueError(f"未知表达式类型: {kind}")


# =========================
# Output
# =========================

def fmt_component(x):
    if isinstance(x, int):
        return str(x)
    return f"'{x}'"


def write_output(quads, filename='output.txt'):
    lines = []
    for i, q in enumerate(quads):
        op, a1, a2, res = q
        line = f"{i}: ({fmt_component(op)}, {fmt_component(a1)}, {fmt_component(a2)}, {fmt_component(res)})"
        lines.append(line)
    with open(filename, 'w', encoding='utf-8') as f:
        f.write('\n'.join(lines))


# =========================
# Main
# =========================

def main():
    with open('input.txt', 'r', encoding='utf-8') as f:
        text = f.read()

    lexer = Lexer(text)
    tokens = lexer.tokenize()

    parser = Parser(tokens)
    ast = parser.parse_program()

    ir = IRGenerator()
    ir.gen_program(ast)

    write_output(ir.quads, 'output.txt')


if __name__ == '__main__':
    main()

