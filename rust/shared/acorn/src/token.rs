//! acorn 8.18.0's token types and keyword table (`dist/acorn.mjs` lines 108-236).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Num,
    Regexp,
    String,
    Name,
    PrivateId,
    Eof,
    BracketL,
    BracketR,
    BraceL,
    BraceR,
    ParenL,
    ParenR,
    Comma,
    Semi,
    Colon,
    Dot,
    Question,
    QuestionDot,
    Arrow,
    Template,
    InvalidTemplate,
    Ellipsis,
    BackQuote,
    DollarBraceL,
    Eq,
    Assign,
    IncDec,
    Prefix,
    LogicalOr,
    LogicalAnd,
    BitwiseOr,
    BitwiseXor,
    BitwiseAnd,
    Equality,
    Relational,
    BitShift,
    PlusMin,
    Modulo,
    Star,
    Slash,
    StarStar,
    Coalesce,
    Break,
    Case,
    Catch,
    Continue,
    Debugger,
    Default,
    Do,
    Else,
    Finally,
    For,
    Function,
    If,
    Return,
    Switch,
    Throw,
    Try,
    Var,
    Const,
    While,
    With,
    New,
    This,
    Super,
    Class,
    Extends,
    Export,
    Import,
    Null,
    True,
    False,
    In,
    Instanceof,
    Typeof,
    Void,
    Delete,
}

impl Type {
    pub fn label(self) -> &'static str {
        use Type::*;
        match self {
            Num => "num",
            Regexp => "regexp",
            String => "string",
            Name => "name",
            PrivateId => "privateId",
            Eof => "eof",
            BracketL => "[",
            BracketR => "]",
            BraceL => "{",
            BraceR => "}",
            ParenL => "(",
            ParenR => ")",
            Comma => ",",
            Semi => ";",
            Colon => ":",
            Dot => ".",
            Question => "?",
            QuestionDot => "?.",
            Arrow => "=>",
            Template => "template",
            InvalidTemplate => "invalidTemplate",
            Ellipsis => "...",
            BackQuote => "`",
            DollarBraceL => "${",
            Eq => "=",
            Assign => "_=",
            IncDec => "++/--",
            Prefix => "!/~",
            LogicalOr => "||",
            LogicalAnd => "&&",
            BitwiseOr => "|",
            BitwiseXor => "^",
            BitwiseAnd => "&",
            Equality => "==/!=/===/!==",
            Relational => "</>/<=/>=",
            BitShift => "<</>>/>>>",
            PlusMin => "+/-",
            Modulo => "%",
            Star => "*",
            Slash => "/",
            StarStar => "**",
            Coalesce => "??",
            Break => "break",
            Case => "case",
            Catch => "catch",
            Continue => "continue",
            Debugger => "debugger",
            Default => "default",
            Do => "do",
            Else => "else",
            Finally => "finally",
            For => "for",
            Function => "function",
            If => "if",
            Return => "return",
            Switch => "switch",
            Throw => "throw",
            Try => "try",
            Var => "var",
            Const => "const",
            While => "while",
            With => "with",
            New => "new",
            This => "this",
            Super => "super",
            Class => "class",
            Extends => "extends",
            Export => "export",
            Import => "import",
            Null => "null",
            True => "true",
            False => "false",
            In => "in",
            Instanceof => "instanceof",
            Typeof => "typeof",
            Void => "void",
            Delete => "delete",
        }
    }

    pub fn keyword(self) -> Option<&'static str> {
        use Type::*;
        Some(match self {
            Break => "break",
            Case => "case",
            Catch => "catch",
            Continue => "continue",
            Debugger => "debugger",
            Default => "default",
            Do => "do",
            Else => "else",
            Finally => "finally",
            For => "for",
            Function => "function",
            If => "if",
            Return => "return",
            Switch => "switch",
            Throw => "throw",
            Try => "try",
            Var => "var",
            Const => "const",
            While => "while",
            With => "with",
            New => "new",
            This => "this",
            Super => "super",
            Class => "class",
            Extends => "extends",
            Export => "export",
            Import => "import",
            Null => "null",
            True => "true",
            False => "false",
            In => "in",
            Instanceof => "instanceof",
            Typeof => "typeof",
            Void => "void",
            Delete => "delete",
            _ => return None,
        })
    }

    pub fn before_expr(self) -> bool {
        use Type::*;
        matches!(
            self,
            BracketL
                | BraceL
                | ParenL
                | Comma
                | Semi
                | Colon
                | Question
                | Arrow
                | Ellipsis
                | DollarBraceL
                | Eq
                | Assign
                | Prefix
                | LogicalOr
                | LogicalAnd
                | BitwiseOr
                | BitwiseXor
                | BitwiseAnd
                | Equality
                | Relational
                | BitShift
                | PlusMin
                | Modulo
                | Star
                | Slash
                | StarStar
                | Coalesce
                | Case
                | Default
                | Do
                | Else
                | Return
                | Throw
                | New
                | Extends
                | In
                | Instanceof
                | Typeof
                | Void
                | Delete
        )
    }

    pub fn starts_expr(self) -> bool {
        use Type::*;
        matches!(
            self,
            Num | Regexp
                | String
                | Name
                | PrivateId
                | BracketL
                | BraceL
                | ParenL
                | IncDec
                | Prefix
                | PlusMin
                | Function
                | New
                | This
                | Super
                | Class
                | Import
                | Null
                | True
                | False
                | Typeof
                | Void
                | Delete
                | BackQuote
                | DollarBraceL
        )
    }

    pub fn is_loop(self) -> bool {
        matches!(self, Type::Do | Type::For | Type::While)
    }

    pub fn is_assign(self) -> bool {
        matches!(self, Type::Eq | Type::Assign)
    }

    pub fn prefix(self) -> bool {
        use Type::*;
        matches!(self, IncDec | Prefix | PlusMin | Typeof | Void | Delete)
    }

    pub fn postfix(self) -> bool {
        matches!(self, Type::IncDec)
    }

    pub fn binop(self) -> Option<u8> {
        use Type::*;
        Some(match self {
            LogicalOr | Coalesce => 1,
            LogicalAnd => 2,
            BitwiseOr => 3,
            BitwiseXor => 4,
            BitwiseAnd => 5,
            Equality => 6,
            Relational | In | Instanceof => 7,
            BitShift => 8,
            PlusMin => 9,
            Modulo | Star | Slash => 10,
            _ => return None,
        })
    }
}

/// The keyword token type a word names, if any (`keywords` in acorn).
pub fn keyword_type(word: &str) -> Option<Type> {
    use Type::*;
    Some(match word {
        "break" => Break,
        "case" => Case,
        "catch" => Catch,
        "continue" => Continue,
        "debugger" => Debugger,
        "default" => Default,
        "do" => Do,
        "else" => Else,
        "finally" => Finally,
        "for" => For,
        "function" => Function,
        "if" => If,
        "return" => Return,
        "switch" => Switch,
        "throw" => Throw,
        "try" => Try,
        "var" => Var,
        "const" => Const,
        "while" => While,
        "with" => With,
        "new" => New,
        "this" => This,
        "super" => Super,
        "class" => Class,
        "extends" => Extends,
        "export" => Export,
        "import" => Import,
        "null" => Null,
        "true" => True,
        "false" => False,
        "in" => In,
        "instanceof" => Instanceof,
        "typeof" => Typeof,
        "void" => Void,
        "delete" => Delete,
        _ => return None,
    })
}
