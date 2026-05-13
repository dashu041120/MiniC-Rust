#include <fstream>
#include <iostream>
#include <set>
#include <string>
#include <unordered_map>
#include <utility>
#include <vector>
#include <algorithm>
#include <cctype>

using namespace std;

struct Node {
    string content;
    int line;
    vector<Node*> children;
    Node(const string& c = "", int l = -1) : content(c), line(l) {}
};

struct Symbol {
    string name;
    string type;
    int scopeId;
    int line;
    bool isConst;
};

struct FunctionSymbolOut {
    string name;
    string retType;
    vector<pair<string, string> > params;
    int line;
};

struct FunctionInfo {
    string name;
    string retType;
    vector<pair<string, string> > params;
    bool hasDecl;
    bool hasDef;
    int firstLine;
    FunctionInfo() : hasDecl(false), hasDef(false), firstLine(-1) {}
};

struct FunctionState {
    string retType;
    int endLine;
    bool hasReturn;
    bool badReturn;
    FunctionState() : endLine(-1), hasReturn(false), badReturn(false) {}
};

static vector<pair<int, int> > g_errors;
static set<int> g_errorLines;

static vector<Symbol> g_constTable;
static vector<Symbol> g_varTable;

static vector<FunctionSymbolOut> g_functionTable;
static unordered_map<string, int> g_functionOutIndex;

static unordered_map<string, FunctionInfo> g_functions;

static vector<unordered_map<string, Symbol> > g_scopes;
static vector<int> g_scopeIds;
static int g_nextScopeId = 0;

static int g_loopDepth = 0;
static int g_switchDepth = 0;

static string trim(const string& s) {
    size_t l = s.find_first_not_of(" \t\r\n");
    if (l == string::npos) return "";
    size_t r = s.find_last_not_of(" \t\r\n");
    return s.substr(l, r - l + 1);
}

static string ltrimSpaces(const string& s) {
    size_t p = s.find_first_not_of(' ');
    if (p == string::npos) return "";
    return s.substr(p);
}

static string nodeKind(const string& s) {
    size_t p = s.find('(');
    if (p == string::npos) return trim(s);
    return trim(s.substr(0, p));
}

static string nodeInner(const string& s) {
    size_t l = s.find('(');
    size_t r = s.rfind(')');
    if (l == string::npos || r == string::npos || r <= l) return "";
    return trim(s.substr(l + 1, r - l - 1));
}

static bool containsWord(const string& s, const string& key) {
    return s.find(key) != string::npos;
}

static bool isKnownType(const string& s) {
    return s == "int" || s == "float" || s == "char" || s == "void" || s == "double";
}

static void addError(int line, int code) {
    if (line <= 0) return;
    if (g_errorLines.find(line) != g_errorLines.end()) return;
    g_errorLines.insert(line);
    g_errors.push_back(make_pair(line, code));
}

static int indentLevel(const string& s) {
    int spaces = 0;
    while (spaces < static_cast<int>(s.size()) && s[spaces] == ' ') ++spaces;
    return spaces / 2;
}

static pair<string, int> parseLine(const string& raw) {
    string s = trim(raw);
    int line = -1;
    size_t rb = s.rfind(']');
    if (rb != string::npos) {
        size_t lb = s.rfind('[', rb);
        if (lb != string::npos) {
            string num = s.substr(lb + 1, rb - lb - 1);
            bool ok = !num.empty();
            for (size_t i = 0; i < num.size(); ++i) {
                if (!isdigit(static_cast<unsigned char>(num[i]))) {
                    ok = false;
                    break;
                }
            }
            if (ok) {
                line = stoi(num);
                s = trim(s.substr(0, lb));
            }
        }
    }
    return make_pair(s, line);
}

static Node* buildTree(const vector<string>& lines) {
    vector<pair<int, Node*> > st;
    Node* root = nullptr;

    for (size_t i = 0; i < lines.size(); ++i) {
        if (trim(lines[i]).empty()) continue;
        int dep = indentLevel(lines[i]);
        pair<string, int> p = parseLine(ltrimSpaces(lines[i]));
        Node* cur = new Node(p.first, p.second);

        while (!st.empty() && st.back().first >= dep) st.pop_back();

        if (st.empty()) root = cur;
        else st.back().second->children.push_back(cur);

        st.push_back(make_pair(dep, cur));
    }

    return root;
}

static int subtreeMaxLine(Node* u) {
    if (u == nullptr) return -1;
    int ans = u->line;
    for (size_t i = 0; i < u->children.size(); ++i) {
        ans = max(ans, subtreeMaxLine(u->children[i]));
    }
    return ans;
}

static bool isIntLiteral(const string& s) {
    if (s.empty()) return false;
    size_t i = (s[0] == '+' || s[0] == '-') ? 1u : 0u;
    if (i >= s.size()) return false;
    for (; i < s.size(); ++i) {
        if (!isdigit(static_cast<unsigned char>(s[i]))) return false;
    }
    return true;
}

static bool isFloatLiteral(const string& s) {
    if (s.empty()) return false;
    bool dot = false;
    bool dig = false;
    size_t i = (s[0] == '+' || s[0] == '-') ? 1u : 0u;
    if (i >= s.size()) return false;

    for (; i < s.size(); ++i) {
        char c = s[i];
        if (isdigit(static_cast<unsigned char>(c))) dig = true;
        else if (c == '.' && !dot) dot = true;
        else return false;
    }

    return dig && dot;
}

static bool isCharLiteral(const string& s) {
    if (s.size() >= 3 && s.front() == '\'' && s.back() == '\'') return true;
    if (s.size() == 1 && isupper(static_cast<unsigned char>(s[0]))) return true;
    return false;
}

static bool isIdentifier(const string& s) {
    if (s.empty()) return false;
    if (!(isalpha(static_cast<unsigned char>(s[0])) || s[0] == '_')) return false;
    for (size_t i = 1; i < s.size(); ++i) {
        if (!(isalnum(static_cast<unsigned char>(s[i])) || s[i] == '_')) return false;
    }
    return true;
}

static bool isArithmeticOp(const string& s) {
    return s == "+" || s == "-" || s == "*" || s == "/";
}

static bool isVarDecl(Node* u) {
    string k = nodeKind(u->content);
    return k == "VarDecl" || k == "VariableDecl";
}

static bool isConstDecl(Node* u) {
    string k = nodeKind(u->content);
    string inner = nodeInner(u->content);
    if (k == "ConstDecl" || k == "ConstDef") return true;
    if (containsWord(k, "Const")) return true;
    if (isVarDecl(u) && (inner.find("const") != string::npos)) return true;
    return false;
}

static bool isParam(Node* u) {
    string k = nodeKind(u->content);
    return k == "Param" || k == "ParamDecl" || k == "Parameter" || k == "FormalParam";
}

static bool isFunctionDeclNode(Node* u) {
    string k = nodeKind(u->content);
    return k == "FunctionDecl" || k == "FuncDecl";
}

static bool isFunctionDefNode(Node* u) {
    string k = nodeKind(u->content);
    return k == "FunctionDef" || k == "FuncDef";
}

static bool isCompound(Node* u) {
    string k = nodeKind(u->content);
    return k == "Compound" || k == "Block" || k == "CompoundStmt";
}

static bool isReturnStmt(Node* u) {
    string k = nodeKind(u->content);
    string t = trim(u->content);
    return k == "ReturnStmt" || k == "Return" || t == "return";
}

static bool isBreakStmt(Node* u) {
    string k = nodeKind(u->content);
    string t = trim(u->content);
    return k == "BreakStmt" || k == "Break" || t == "break";
}

static bool isLoopStmt(Node* u) {
    string k = nodeKind(u->content);
    return k == "WhileStmt" || k == "While" ||
           k == "ForStmt" || k == "For" ||
           k == "DoWhileStmt" || k == "DoWhile";
}

static bool isSwitchStmt(Node* u) {
    string k = nodeKind(u->content);
    return k == "SwitchStmt" || k == "Switch";
}

static bool isCallNode(Node* u) {
    string k = nodeKind(u->content);
    return k == "CallExpr" || k == "Call" || k == "FuncCall" || k == "FunctionCall";
}

static string normalizeType(string t) {
    t = trim(t);
    vector<string> parts;
    string cur;
    for (size_t i = 0; i < t.size(); ++i) {
        if (isspace(static_cast<unsigned char>(t[i]))) {
            if (!cur.empty()) {
                parts.push_back(cur);
                cur.clear();
            }
        } else {
            cur.push_back(t[i]);
        }
    }
    if (!cur.empty()) parts.push_back(cur);

    string out;
    for (size_t i = 0; i < parts.size(); ++i) {
        if (parts[i] == "const") continue;
        if (!out.empty()) out.push_back(' ');
        out += parts[i];
    }
    return trim(out);
}

static pair<string, string> splitTypeName(const string& s) {
    string t = trim(s);
    if (t == "void") return make_pair(string("void"), string(""));
    size_t pos = t.find_last_of(" \t");
    if (pos == string::npos) return make_pair(string(""), t);
    return make_pair(trim(t.substr(0, pos)), trim(t.substr(pos + 1)));
}

static pair<string, string> parseDecl(Node* u) {
    pair<string, string> p = splitTypeName(nodeInner(u->content));
    p.first = normalizeType(p.first);
    return p;
}

static FunctionInfo parseFunctionHeader(Node* u) {
    FunctionInfo f;
    f.firstLine = u->line;

    pair<string, string> p = splitTypeName(nodeInner(u->content));
    f.retType = normalizeType(p.first);
    f.name = trim(p.second);

    for (size_t i = 0; i < u->children.size(); ++i) {
        if (isParam(u->children[i])) {
            pair<string, string> q = parseDecl(u->children[i]);
            if (!q.second.empty()) f.params.push_back(q);
        }
    }
    return f;
}

static bool sameSignature(const FunctionInfo& a, const FunctionInfo& b) {
    if (a.name != b.name) return false;
    if (a.retType != b.retType) return false;
    if (a.params.size() != b.params.size()) return false;
    for (size_t i = 0; i < a.params.size(); ++i) {
        if (a.params[i].first != b.params[i].first) return false;
    }
    return true;
}

static void pushScope() {
    g_scopes.push_back(unordered_map<string, Symbol>());
    g_scopeIds.push_back(g_nextScopeId++);
}

static void popScope() {
    if (!g_scopes.empty()) g_scopes.pop_back();
    if (!g_scopeIds.empty()) g_scopeIds.pop_back();
}

static int currentScopeId() {
    if (g_scopeIds.empty()) return -1;
    return g_scopeIds.back();
}

static bool existsCurrentScope(const string& name) {
    if (g_scopes.empty()) return false;
    return g_scopes.back().find(name) != g_scopes.back().end();
}

static Symbol* lookupSymbol(const string& name) {
    for (int i = static_cast<int>(g_scopes.size()) - 1; i >= 0; --i) {
        auto it = g_scopes[static_cast<size_t>(i)].find(name);
        if (it != g_scopes[static_cast<size_t>(i)].end()) return &it->second;
    }
    return nullptr;
}

static void insertSymbol(const string& name, const string& type, int line, bool isConstFlag) {
    Symbol s;
    s.name = name;
    s.type = type;
    s.scopeId = currentScopeId();
    s.line = line;
    s.isConst = isConstFlag;
    g_scopes.back()[name] = s;

    if (isConstFlag) g_constTable.push_back(s);
    else g_varTable.push_back(s);
}

static void addFunctionOutput(const FunctionInfo& f) {
    if (g_functionOutIndex.find(f.name) != g_functionOutIndex.end()) return;
    FunctionSymbolOut out;
    out.name = f.name;
    out.retType = f.retType;
    out.params = f.params;
    out.line = f.firstLine;
    g_functionOutIndex[f.name] = static_cast<int>(g_functionTable.size());
    g_functionTable.push_back(out);
}

static void registerFunctionDeclOnly(Node* u) {
    FunctionInfo cur = parseFunctionHeader(u);
    if (cur.name.empty()) return;

    auto it = g_functions.find(cur.name);
    if (it == g_functions.end()) {
        cur.hasDecl = true;
        cur.hasDef = false;
        g_functions[cur.name] = cur;
        addFunctionOutput(cur);
        return;
    }

    FunctionInfo& old = it->second;
    if (!sameSignature(old, cur)) {
        addError(u->line, 303);
        return;
    }

    if (old.hasDecl) {
        addError(u->line, 303);
        return;
    }
}

static void registerFunctionDefOnly(Node* u) {
    FunctionInfo cur = parseFunctionHeader(u);
    if (cur.name.empty()) return;

    auto it = g_functions.find(cur.name);
    if (it == g_functions.end()) {
        cur.hasDecl = false;
        cur.hasDef = true;
        g_functions[cur.name] = cur;
        addFunctionOutput(cur);
        return;
    }

    FunctionInfo& old = it->second;
    if (!sameSignature(old, cur)) {
        addError(u->line, 303);
        return;
    }

    if (old.hasDef) {
        addError(u->line, 303);
        return;
    }

    old.hasDef = true;
}

static string inferExprType(Node* u);
static void analyzeNode(Node* u, FunctionState* func, bool reuseScope);

static string functionNameFromCall(Node* u) {
    string inner = nodeInner(u->content);
    if (!inner.empty()) return inner;

    if (!u->children.empty()) {
        string first = trim(u->children[0]->content);
        if (isIdentifier(first)) return first;
    }

    string t = trim(u->content);
    if (isIdentifier(t)) return t;
    return "";
}

static vector<Node*> callArgs(Node* u, const string& fname) {
    vector<Node*> args = u->children;
    if (!args.empty()) {
        string first = trim(args[0]->content);
        if (first == fname) args.erase(args.begin());
    }
    return args;
}

static string inferCallType(Node* u) {
    string fname = functionNameFromCall(u);
    auto it = g_functions.find(fname);
    if (it == g_functions.end()) {
        addError(u->line, 304);
        return "error";
    }

    const FunctionInfo& f = it->second;
    vector<Node*> args = callArgs(u, fname);

    if (args.size() != f.params.size()) {
        addError(u->line, 305);
        return f.retType;
    }

    for (size_t i = 0; i < args.size(); ++i) {
        string at = inferExprType(args[i]);
        if (at != "error" && at != f.params[i].first) {
            addError(u->line, 306);
            break;
        }
    }

    return f.retType;
}

static string inferLeafType(Node* u) {
    string s = trim(u->content);

    if (isIntLiteral(s)) return "int";
    if (isFloatLiteral(s)) return "float";
    if (isCharLiteral(s)) return "char";

    if (isIdentifier(s) && !isKnownType(s)) {
        Symbol* sym = lookupSymbol(s);
        if (sym == nullptr) {
            addError(u->line, 302);
            return "error";
        }
        return sym->type;
    }

    return "error";
}

static string inferExprType(Node* u) {
    if (u == nullptr) return "error";
    string s = trim(u->content);

    if (isCallNode(u)) return inferCallType(u);

    if (isArithmeticOp(s)) {
        if (u->children.size() < 2) return "error";
        string lt = inferExprType(u->children[0]);
        string rt = inferExprType(u->children[1]);
        if (lt != "error" && rt != "error" && lt != rt) {
            addError(u->line, 310);
            return "error";
        }
        return lt;
    }

    if (u->children.empty()) return inferLeafType(u);

    if (u->children.size() == 1) return inferExprType(u->children[0]);

    for (size_t i = 0; i < u->children.size(); ++i) {
        (void)inferExprType(u->children[i]);
    }
    return "error";
}

static string extractAssignLhsName(Node* lhs) {
    if (lhs == nullptr) return "";
    string s = trim(lhs->content);
    if (isIdentifier(s) && !isKnownType(s)) return s;

    for (size_t i = 0; i < lhs->children.size(); ++i) {
        string t = extractAssignLhsName(lhs->children[i]);
        if (!t.empty()) return t;
    }
    return "";
}

static void analyzeAssignment(Node* u) {
    if (u->children.size() < 2) return;

    string name = extractAssignLhsName(u->children[0]);
    if (!name.empty()) {
        Symbol* sym = lookupSymbol(name);
        if (sym == nullptr) addError(u->children[0]->line, 302);
        else if (sym->isConst) addError(u->children[0]->line, 309);
    }

    (void)inferExprType(u->children[1]);
}

static void analyzeReturn(Node* u, FunctionState* func) {
    if (func == nullptr) return;

    func->hasReturn = true;

    if (func->retType == "void") {
        func->badReturn = true;
        return;
    }

    if (u->children.empty()) {
        func->badReturn = true;
        return;
    }

    string t = inferExprType(u->children[0]);
    if (t != "error" && t != func->retType) {
        func->badReturn = true;
    }
}

static Node* findFunctionBody(Node* u) {
    for (size_t i = 0; i < u->children.size(); ++i) {
        if (isCompound(u->children[i])) return u->children[i];
    }
    return nullptr;
}

static bool hasFunctionBody(Node* u) {
    return findFunctionBody(u) != nullptr;
}

static void analyzeFunctionLikeDef(Node* u) {
    registerFunctionDefOnly(u);

    FunctionInfo f = parseFunctionHeader(u);
    if (f.name.empty()) return;

    Node* body = findFunctionBody(u);
    if (body == nullptr) return;

    FunctionState st;
    st.retType = f.retType;
    st.endLine = subtreeMaxLine(body);

    pushScope();
    for (size_t i = 0; i < f.params.size(); ++i) {
        const string& ptype = f.params[i].first;
        const string& pname = f.params[i].second;
        if (pname.empty()) continue;
        if (existsCurrentScope(pname)) addError(u->line, 301);
        else insertSymbol(pname, ptype, u->line, false);
    }

    analyzeNode(body, &st, true);

    if (isKnownType(st.retType)) {
        if (st.retType == "void") {
            if (st.hasReturn) addError(st.endLine, 307);
        } else {
            if (!st.hasReturn || st.badReturn) addError(st.endLine, 307);
        }
    }

    popScope();
}

static void analyzeNode(Node* u, FunctionState* func, bool reuseScope) {
    if (u == nullptr) return;

    if (isFunctionDeclNode(u)) {
        if (hasFunctionBody(u)) analyzeFunctionLikeDef(u);
        else registerFunctionDeclOnly(u);
        return;
    }

    if (isFunctionDefNode(u)) {
        analyzeFunctionLikeDef(u);
        return;
    }

    if (isCompound(u)) {
        if (!reuseScope) pushScope();
        for (size_t i = 0; i < u->children.size(); ++i) {
            analyzeNode(u->children[i], func, false);
        }
        if (!reuseScope) popScope();
        return;
    }

    if (isVarDecl(u) || isConstDecl(u)) {
        pair<string, string> decl = parseDecl(u);
        bool constFlag = isConstDecl(u);

        if (!decl.second.empty()) {
            if (existsCurrentScope(decl.second)) addError(u->line, 301);
            else insertSymbol(decl.second, decl.first, u->line, constFlag);
        }

        if (!u->children.empty()) {
            (void)inferExprType(u->children[0]);
        }
        return;
    }

    if (isReturnStmt(u)) {
        analyzeReturn(u, func);
        return;
    }

    if (trim(u->content) == "=") {
        analyzeAssignment(u);
        return;
    }

    if (isBreakStmt(u)) {
        if (g_loopDepth == 0 && g_switchDepth == 0) addError(u->line, 308);
        return;
    }

    if (isLoopStmt(u)) {
        ++g_loopDepth;
        for (size_t i = 0; i < u->children.size(); ++i) {
            analyzeNode(u->children[i], func, false);
        }
        --g_loopDepth;
        return;
    }

    if (isSwitchStmt(u)) {
        ++g_switchDepth;
        for (size_t i = 0; i < u->children.size(); ++i) {
            analyzeNode(u->children[i], func, false);
        }
        --g_switchDepth;
        return;
    }

    if (isCallNode(u)) {
        (void)inferCallType(u);
        return;
    }

    if (isArithmeticOp(trim(u->content))) {
        (void)inferExprType(u);
        return;
    }

    if (u->children.empty()) {
        string s = trim(u->content);
        if (isIdentifier(s) && !isKnownType(s)) {
            Symbol* sym = lookupSymbol(s);
            if (sym == nullptr) addError(u->line, 302);
        }
        return;
    }

    for (size_t i = 0; i < u->children.size(); ++i) {
        analyzeNode(u->children[i], func, false);
    }
}

static void writeErrors() {
    sort(g_errors.begin(), g_errors.end());
    ofstream out("output.txt");
    for (size_t i = 0; i < g_errors.size(); ++i) {
        out << g_errors[i].first << ' ' << g_errors[i].second << '\n';
    }
}

static void writeConstTable() {
    ofstream out("const.txt");
    for (size_t i = 0; i < g_constTable.size(); ++i) {
        out << g_constTable[i].name << ' '
            << g_constTable[i].type << ' '
            << g_constTable[i].scopeId << ' '
            << g_constTable[i].line << '\n';
    }
}

static void writeVarTable() {
    ofstream out("var.txt");
    for (size_t i = 0; i < g_varTable.size(); ++i) {
        out << g_varTable[i].name << ' '
            << g_varTable[i].type << ' '
            << g_varTable[i].scopeId << ' '
            << g_varTable[i].line << '\n';
    }
}

static void writeFunctionTable() {
    ofstream out("function.txt");
    for (size_t i = 0; i < g_functionTable.size(); ++i) {
        out << g_functionTable[i].name << ' '
            << g_functionTable[i].retType << ' '
            << g_functionTable[i].line << ' '
            << g_functionTable[i].params.size();
        for (size_t j = 0; j < g_functionTable[i].params.size(); ++j) {
            out << ' '
                << g_functionTable[i].params[j].first
                << ':'
                << g_functionTable[i].params[j].second;
        }
        out << '\n';
    }
}

int main() {
    ios::sync_with_stdio(false);
    cin.tie(nullptr);

    ifstream in("input.txt");
    vector<string> lines;
    string line;
    while (getline(in, line)) {
        lines.push_back(line);
    }

    Node* root = buildTree(lines);

    pushScope();
    if (root != nullptr) analyzeNode(root, nullptr, false);
    popScope();

    writeErrors();
    writeConstTable();
    writeVarTable();
    writeFunctionTable();

    return 0;
}

