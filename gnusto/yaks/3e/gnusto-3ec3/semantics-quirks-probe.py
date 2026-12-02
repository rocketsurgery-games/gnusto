"""Run grue-test with the evaluator instrumented to count reliance on Python-isms."""
import sys, collections, atexit
sys.path.insert(0, 'src')
from grue import expr as E
from grue import runtime as R
from grue.sexpr import Symbol, Keyword, SList

hits = collections.Counter()
examples = collections.defaultdict(list)
def hit(k, ex):
    hits[k] += 1
    if len(examples[k]) < 4: examples[k].append(ex)

Ev = E.ExprEvaluator
orig_eval = Ev.eval
def eval_(self, expr, env=None):
    r = orig_eval(self, expr, env)
    if isinstance(expr, Symbol):
        n = expr.name
        if n.lower() not in ('true','false','nil') and isinstance(r, str) and r == n and not n.startswith('@'):
            # self-evaluated ALL-CAPS (or a global that happens to equal its name)
            if n.isupper() or (n.startswith('-') and n[1:].isupper()):
                hit('allcaps-selfeval', n)
    return r
Ev.eval = eval_

orig_eq = Ev._eval_eq
def eq(self, form, env=None):
    a = self.eval(form[1], env); b = self.eval(form[2], env)
    ta, tb = type(a), type(b)
    if (ta is bool) != (tb is bool) and (isinstance(a,int) and isinstance(b,int)):
        hit('eq-bool-int', str(form))
    if ta is not tb and not (a is None or b is None):
        hit('eq-mixed-types:%s/%s' % (ta.__name__, tb.__name__), str(form))
    return a == b
Ev._eval_eq = eq

for opname in ('_eval_gt','_eval_lt','_eval_gte','_eval_lte'):
    o = getattr(Ev, opname)
    def mk(o, opname):
        def f(self, form, env=None):
            a = self.eval(form[1], env); b = self.eval(form[2], env)
            if not (type(a) is int and type(b) is int):
                hit('cmp-nonint:%s/%s' % (type(a).__name__, type(b).__name__), str(form))
            return o(self, form, env)
        return f
    setattr(Ev, opname, mk(o, opname))

for opname in ('_eval_add','_eval_sub','_eval_mul','_eval_div','_eval_mod'):
    o = getattr(Ev, opname)
    def mk2(o, opname):
        def f(self, form, env=None):
            for it in form.items[1:]:
                v = self.eval(it, env)
                if type(v) is not int:
                    hit('arith-nonint:%s' % type(v).__name__, str(form))
            return o(self, form, env)
        return f
    setattr(Ev, opname, mk2(o, opname))

def str_(self, form, env=None):
    parts = []
    for item in form.items[1:]:
        v = self.eval(item, env)
        if not isinstance(v, str):
            hit('str-nonstring:%s' % type(v).__name__, str(form)[:100])
        parts.append(str(v))
    return "".join(parts)
Ev._eval_str = str_

o_kw = Ev._eval_keyword_lookup
def kw(self, key, form, env=None):
    t = self.eval(form[1], env)
    if isinstance(t, list): hit('kw-lookup-on-list', str(form)[:100])
    if isinstance(t, dict): hit('kw-lookup-on-dict', str(form)[:100])
    return o_kw(self, key, form, env)
Ev._eval_keyword_lookup = kw

o_ra = E.EffectInterpreter._resolve_arg
def ra(self, arg):
    if isinstance(arg, list) and arg and isinstance(arg[0], str):
        hit('effect-arg-evaluated', str(arg)[:100])
    return o_ra(self, arg)
E.EffectInterpreter._resolve_arg = ra

o_md = Ev._eval_mutation_dispatch
def md(self, form, env=None):
    if self._allow_mutations: hit('inline-mutation:%s' % form[0].name, str(form)[:100])
    return o_md(self, form, env)
Ev._eval_mutation_dispatch = md

o_ex = E.EffectExecutor.execute
def ex(self, expr):
    hit('EffectExecutor.execute', str(expr)[:80])
    return o_ex(self, expr)
E.EffectExecutor.execute = ex

o_gg = R.GrueRuntime.get_global
def gg(self, name):
    if name in self.world.constants: hit('constant-reeval', name)
    return o_gg(self, name)
R.GrueRuntime.get_global = gg

o_env = E.Environment.lookup
def envl(self, name):
    return o_env(self, name)

@atexit.register
def report():
    out = open(sys.argv[1] if False else '/dev/stderr', 'w')
    print("\n===== QUIRK HITS =====", file=sys.stderr)
    for k, n in sorted(hits.items(), key=lambda x: -x[1]):
        print(f"{n:8d}  {k}", file=sys.stderr)
        for e in examples[k]: print(f"            e.g. {e}", file=sys.stderr)

from grue.test import main
sys.argv = ['grue-test', '.', '-q']
main()
