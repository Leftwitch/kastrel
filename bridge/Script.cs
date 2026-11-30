using System;
using System.Collections.Generic;
using System.Globalization;
using System.Reflection;

namespace Kastrel.ArchipelagoBridge
{
    /// <summary>
    /// The small language recipes are written in. It only reads members, creates objects and
    /// calls methods of types that are already loaded in the game, all found by name.
    ///
    ///   path       Namespace.Type::Member.Member   (static start)
    ///              variable.Member                 (start at a variable)
    ///   argument   $host  $port:int  "text"  12  true  null  variable  path
    ///   condition  isnull x | notnull x | istrue x | isfalse x | equal x == y | notequal x == y
    ///              (x, y: expressions; alternatives are joined with " || ")
    ///   step       set target expression | call path(arguments) | new Type(arguments)
    ///   expression new Type(arguments) | path(arguments) | argument
    /// </summary>
    public class Script
    {
        const BindingFlags All = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static | BindingFlags.Instance | BindingFlags.FlattenHierarchy;

        readonly Dictionary<string, object> vars = new Dictionary<string, object>();
        readonly Dictionary<string, Type> types = new Dictionary<string, Type>();
        bool triedGameAssembly;

        public Script(IDictionary<string, string> values)
        {
            foreach (var kv in values) vars["$" + kv.Key] = kv.Value;
        }

        // ------------------------------------------------------------ types

        public Type FindType(string name)
        {
            Type t;
            if (types.TryGetValue(name, out t)) return t;
            t = Search(name);
            if (t == null && !triedGameAssembly)
            {
                // game code is loaded lazily; a lookup by name does not trigger that
                triedGameAssembly = true;
                try { Assembly.Load("Assembly-CSharp"); } catch { }
                t = Search(name);
            }
            if (t != null) types[name] = t;
            return t;
        }

        static Type Search(string name)
        {
            foreach (var asm in AppDomain.CurrentDomain.GetAssemblies())
            {
                Type t = null;
                try { t = asm.GetType(name, false); } catch { }
                if (t != null) return t;
            }
            return null;
        }

        // ------------------------------------------------------------ members

        static MemberInfo FindMember(Type type, string name)
        {
            for (var t = type; t != null; t = t.BaseType)
            {
                var f = t.GetField(name, All | BindingFlags.DeclaredOnly);
                if (f != null) return f;
                var p = t.GetProperty(name, All | BindingFlags.DeclaredOnly);
                if (p != null) return p;
            }
            return null;
        }

        static object Get(Type type, object target, string name)
        {
            var m = FindMember(type, name);
            var f = m as FieldInfo;
            if (f != null) return f.GetValue(f.IsStatic ? null : target);
            var p = m as PropertyInfo;
            if (p != null) return p.GetValue(p.GetGetMethod(true).IsStatic ? null : target, null);
            throw new MissingMemberException(type.FullName + " has no member " + name);
        }

        static void Set(Type type, object target, string name, object value)
        {
            var m = FindMember(type, name);
            var f = m as FieldInfo;
            if (f != null) { f.SetValue(f.IsStatic ? null : target, Convert(value, f.FieldType)); return; }
            var p = m as PropertyInfo;
            if (p != null) { p.SetValue(target, Convert(value, p.PropertyType), null); return; }
            throw new MissingMemberException(type.FullName + " has no member " + name);
        }

        /// <summary>Splits "Type::A.B" or "variable.A.B" into its start and the member names.</summary>
        void Start(string path, out Type type, out object value, out string[] members, out bool isStatic)
        {
            path = path.Trim();
            var sep = path.IndexOf("::", StringComparison.Ordinal);
            if (sep >= 0)
            {
                var typeName = path.Substring(0, sep).Trim();
                type = FindType(typeName);
                if (type == null) throw new TypeLoadException("Type not found: " + typeName);
                value = null;
                isStatic = true;
                members = path.Substring(sep + 2).Split('.');
                return;
            }
            var parts = path.Split('.');
            if (!vars.TryGetValue(parts[0], out value)) throw new ArgumentException("Unknown name: " + parts[0]);
            type = value == null ? null : value.GetType();
            isStatic = false;
            members = new string[parts.Length - 1];
            Array.Copy(parts, 1, members, 0, members.Length);
        }

        /// <summary>Value at a path. A null on the way gives null.</summary>
        object Resolve(string path)
        {
            Type type; object value; string[] members; bool isStatic;
            Start(path, out type, out value, out members, out isStatic);
            for (var i = 0; i < members.Length; i++)
            {
                if (!(isStatic && i == 0) && IsNull(value)) return null;
                value = Get(isStatic && i == 0 ? type : value.GetType(), value, members[i].Trim());
            }
            return value;
        }

        // ------------------------------------------------------------ values

        public static bool IsNull(object o)
        {
            if (o == null) return true;
            // destroyed Unity objects are not null references but compare equal to null
            var u = o as UnityEngine.Object;
            return !ReferenceEquals(u, null) && u == null;
        }

        static object Convert(object value, Type to)
        {
            if (value == null || to.IsInstanceOfType(value)) return value;
            if (to.IsEnum) return value is string ? Enum.Parse(to, (string)value, true) : Enum.ToObject(to, value);
            var under = Nullable.GetUnderlyingType(to);
            return System.Convert.ChangeType(value, under ?? to, CultureInfo.InvariantCulture);
        }

        static bool Fits(object value, Type to)
        {
            if (value == null) return !to.IsValueType || Nullable.GetUnderlyingType(to) != null;
            if (to.IsInstanceOfType(value)) return true;
            if (to.IsEnum) return value is string || value is int;
            return value is IConvertible && typeof(IConvertible).IsAssignableFrom(Nullable.GetUnderlyingType(to) ?? to);
        }

        object Argument(string token)
        {
            token = token.Trim();
            if (token.Length >= 2 && token[0] == '"' && token[token.Length - 1] == '"') return token.Substring(1, token.Length - 2);
            if (token == "null") return null;
            if (token == "true") return true;
            if (token == "false") return false;
            int n;
            if (int.TryParse(token, NumberStyles.Integer, CultureInfo.InvariantCulture, out n)) return n;
            if (token.StartsWith("$"))
            {
                var cast = token.IndexOf(':');
                var name = cast < 0 ? token : token.Substring(0, cast);
                object v;
                if (!vars.TryGetValue(name, out v)) throw new ArgumentException("Unknown value: " + name);
                if (cast < 0) return v;
                switch (token.Substring(cast + 1))
                {
                    case "int": return int.Parse((string)v, CultureInfo.InvariantCulture);
                    case "long": return long.Parse((string)v, CultureInfo.InvariantCulture);
                    case "float": return float.Parse((string)v, CultureInfo.InvariantCulture);
                    case "bool": return bool.Parse((string)v);
                    default: return v;
                }
            }
            return Resolve(token);
        }

        object[] Arguments(string list)
        {
            var args = new List<object>();
            var cur = new System.Text.StringBuilder();
            var quoted = false;
            var any = false;
            foreach (var c in list)
            {
                if (c == '"') quoted = !quoted;
                if (c == ',' && !quoted) { args.Add(Argument(cur.ToString())); cur.Length = 0; continue; }
                cur.Append(c);
                if (!char.IsWhiteSpace(c)) any = true;
            }
            if (any) args.Add(Argument(cur.ToString()));
            return args.ToArray();
        }

        /// <summary>A generic method with its type parameters taken from the arguments, or null.</summary>
        static MethodInfo Close(MethodInfo generic, object[] args)
        {
            if (generic == null) return null;
            var ps = generic.GetParameters();
            if (ps.Length != args.Length) return null;
            var bound = new Type[generic.GetGenericArguments().Length];
            for (var i = 0; i < ps.Length; i++)
            {
                var t = ps[i].ParameterType;
                if (t.IsGenericParameter && args[i] != null) bound[t.GenericParameterPosition] = args[i].GetType();
            }
            foreach (var b in bound) if (b == null) return null;
            try { return generic.MakeGenericMethod(bound); } catch { return null; }
        }

        /// <summary>The overload that takes these arguments, preferring exact parameter types.</summary>
        static T Pick<T>(IEnumerable<T> candidates, object[] args, object[] converted) where T : MethodBase
        {
            T best = null;
            var bestScore = -1;
            foreach (var candidate in candidates)
            {
                var c = candidate;
                if (c.IsGenericMethodDefinition)
                {
                    // Save<T>(key, T value, file): T follows from the argument given for it
                    c = Close(c as MethodInfo, args) as T;
                    if (c == null) continue;
                }
                var ps = c.GetParameters();
                if (ps.Length != args.Length) continue;
                var ok = true;
                var score = 0;
                for (var i = 0; i < ps.Length && ok; i++)
                {
                    ok = Fits(args[i], ps[i].ParameterType);
                    if (ok && args[i] != null && ps[i].ParameterType == args[i].GetType()) score++;
                }
                if (ok && score > bestScore) { best = c; bestScore = score; }
            }
            if (best == null) return null;
            var chosen = best.GetParameters();
            for (var i = 0; i < chosen.Length; i++) converted[i] = Convert(args[i], chosen[i].ParameterType);
            return best;
        }

        // ------------------------------------------------------------ statements

        public object Eval(string expr)
        {
            expr = expr.Trim();
            var open = expr.IndexOf('(');
            if (open < 0 || !expr.EndsWith(")")) return Argument(expr);
            var head = expr.Substring(0, open).Trim();
            var args = Arguments(expr.Substring(open + 1, expr.Length - open - 2));
            var converted = new object[args.Length];

            if (head.StartsWith("new "))
            {
                var typeName = head.Substring(4).Trim();
                var type = FindType(typeName);
                if (type == null) throw new TypeLoadException("Type not found: " + typeName);
                var ctor = Pick(type.GetConstructors(BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance), args, converted);
                if (ctor == null) throw new MissingMethodException("No matching constructor: " + typeName);
                return ctor.Invoke(converted);
            }

            var dot = head.LastIndexOf('.');
            var sep = head.LastIndexOf("::", StringComparison.Ordinal);
            string ownerPath, method;
            if (sep >= 0 && sep + 1 > dot) { ownerPath = null; method = head.Substring(sep + 2); }
            else if (dot >= 0) { ownerPath = head.Substring(0, dot); method = head.Substring(dot + 1); }
            else throw new ArgumentException("Not a call: " + expr);

            Type ownerType; object owner;
            if (ownerPath == null)
            {
                ownerType = FindType(head.Substring(0, sep).Trim());
                if (ownerType == null) throw new TypeLoadException("Type not found: " + head.Substring(0, sep));
                owner = null;
            }
            else
            {
                owner = Resolve(ownerPath);
                if (IsNull(owner)) throw new NullReferenceException(ownerPath + " is null");
                ownerType = owner.GetType();
            }
            var found = new List<MethodInfo>();
            for (var t = ownerType; t != null; t = t.BaseType)
                foreach (var m in t.GetMethods(All | BindingFlags.DeclaredOnly))
                    if (m.Name == method.Trim()) found.Add(m);
            var target = Pick(found, args, converted);
            if (target == null) throw new MissingMethodException("No matching method: " + head);
            return target.Invoke(target.IsStatic ? null : owner, converted);
        }

        public void Run(string step)
        {
            step = step.Trim();
            if (step.StartsWith("call ")) { Eval(step.Substring(5)); return; }
            if (step.StartsWith("new ")) { Eval(step); return; }
            if (!step.StartsWith("set ")) throw new ArgumentException("Unknown step: " + step);
            var rest = step.Substring(4).TrimStart();
            var space = rest.IndexOf(' ');
            if (space < 0) throw new ArgumentException("Incomplete step: " + step);
            var target = rest.Substring(0, space);
            var value = Eval(rest.Substring(space + 1));
            if (target.IndexOf("::", StringComparison.Ordinal) < 0 && target.IndexOf('.') < 0) { vars[target] = value; return; }
            var last = target.LastIndexOf('.');
            var sep = target.LastIndexOf("::", StringComparison.Ordinal);
            if (sep >= 0 && sep + 1 > last)
            {
                var type = FindType(target.Substring(0, sep).Trim());
                if (type == null) throw new TypeLoadException("Type not found: " + target.Substring(0, sep));
                Set(type, null, target.Substring(sep + 2), value);
                return;
            }
            var owner = Resolve(target.Substring(0, last));
            if (IsNull(owner)) throw new NullReferenceException(target.Substring(0, last) + " is null");
            Set(owner.GetType(), owner, target.Substring(last + 1), value);
        }

        /// <summary>
        /// True if one of the alternatives separated by " || " holds. An alternative that cannot
        /// be evaluated (type not loaded yet, key missing, ...) counts as false.
        /// </summary>
        public bool Check(string condition, out string problem)
        {
            problem = null;
            foreach (var alternative in condition.Split(new[] { " || " }, StringSplitOptions.None))
            {
                string p;
                if (CheckOne(alternative, out p)) { problem = null; return true; }
                if (problem == null) problem = p;
            }
            return false;
        }

        bool CheckOne(string condition, out string problem)
        {
            problem = null;
            condition = condition.Trim();
            var space = condition.IndexOf(' ');
            if (space < 0) { problem = "incomplete condition"; return false; }
            var op = condition.Substring(0, space);
            var rest = condition.Substring(space + 1);
            try
            {
                if (op == "equal" || op == "notequal")
                {
                    var eq = rest.IndexOf(" == ", StringComparison.Ordinal);
                    if (eq < 0) { problem = op + " needs two values separated by =="; return false; }
                    var a = Eval(rest.Substring(0, eq));
                    var b = Eval(rest.Substring(eq + 4));
                    var same = string.Equals(System.Convert.ToString(a, CultureInfo.InvariantCulture), System.Convert.ToString(b, CultureInfo.InvariantCulture), StringComparison.Ordinal);
                    return same == (op == "equal");
                }
                var v = Eval(rest);
                switch (op)
                {
                    case "isnull": return IsNull(v);
                    case "notnull": return !IsNull(v);
                    case "istrue": return v is bool && (bool)v;
                    case "isfalse": return v is bool && !(bool)v;
                    default: problem = "unknown condition " + op; return false;
                }
            }
            catch (Exception e)
            {
                while (e is TargetInvocationException && e.InnerException != null) e = e.InnerException;
                problem = e.Message;
                return false;
            }
        }
    }
}
