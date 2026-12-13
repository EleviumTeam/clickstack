"""Independent guard strategy model, not the production compiler or verifier."""
import json

MAX_SAFE = 9007199254740991
fields = {'left': ('UIntA', MAX_SAFE), 'right': ('UIntB', MAX_SAFE), 'flag': ('BoolA', None), 'other_flag': ('BoolB', None)}

def const(value, type_id='RoleBool'):
    return dict(kind='const', type=type_id, value=value)

def logical(kind, values):
    return dict(kind=kind, items=values)

def bit(term, index):
    if term['kind'] == 'u64':
        return const(bool(term['value'] & (1 << index)))
    return dict(kind='bit_test', value=dict(kind='ref', path='state.' + term['field']), bit=const(index, 'cs_rule_bit_index'))

def boolean(term):
    if term['kind'] == 'bool':
        return const(term['value'])
    type_id, bound = fields[term['field']]
    assert bound is None
    return dict(kind='eq', left=dict(kind='ref', path='state.' + term['field']), right=const(True, type_id))

def family(term):
    if term['kind'] in ('bool', 'u64'):
        return term['kind']
    assert term['kind'] == 'state'
    return 'bool' if fields[term['field']][1] is None else 'u64'

def maximum(term):
    value = term['value'] if term['kind'] == 'u64' else fields[term['field']][1]
    assert type(value) is int and 0 <= value <= MAX_SAFE
    return value

def numeric(kind, left, right):
    width = max(maximum(left).bit_length(), maximum(right).bit_length(), 1)
    def equal(first, end):
        return logical('and', [dict(kind='eq', left=bit(left,i), right=bit(right,i)) for i in range(first,end)])
    def less(first, end):
        if end-first == 1:
            return logical('and', [dict(kind='not',value=bit(left,first)),bit(right,first)])
        middle = first + (end-first)//2
        return logical('or',[less(middle,end),logical('and',[equal(middle,end),less(first,middle)])])
    if kind == 'eq':
        return equal(0,width)
    if kind == 'lt':
        return less(0,width)
    return logical('or',[less(0,width),equal(0,width)])

def lower(predicate):
    kind = predicate['kind']
    if kind == 'bool':
        return boolean(predicate)
    if kind == 'not':
        return dict(kind='not',value=lower(predicate['value']))
    if kind in ('all','any'):
        return logical('and' if kind == 'all' else 'or',[lower(p) for p in predicate['values']])
    if kind == 'is_true':
        return boolean(predicate['value'])
    assert kind in ('eq','lt','lte')
    left,right=predicate['left'],predicate['right']
    assert family(left) == family(right)
    if family(left) == 'bool':
        assert kind == 'eq'
        return dict(kind='eq',left=boolean(left),right=boolean(right))
    return numeric(kind,left,right)

def evaluate(expr, state):
    kind=expr['kind']
    if kind == 'const': return expr['value']
    if kind == 'ref': return state[expr['path'].split('.',1)[1]]
    if kind == 'not': return not evaluate(expr['value'],state)
    if kind in ('and','or'):
        values=[evaluate(p,state) for p in expr['items']]
        return all(values) if kind == 'and' else any(values)
    if kind == 'eq': return evaluate(expr['left'],state) == evaluate(expr['right'],state)
    if kind == 'bit_test': return bool(evaluate(expr['value'],state) & (1 << evaluate(expr['bit'],state)))
    raise AssertionError(kind)

def size_depth(expr):
    children=[]
    for key in ('left','right','value','bit'):
        if type(expr.get(key)) is dict: children.append(expr[key])
    children += expr.get('items',[])
    stats=[size_depth(p) for p in children]
    return 1+sum(n for n,d in stats),1+max([d for n,d in stats] or [0])

left,right=dict(kind='state',field='left'),dict(kind='state',field='right')
samples=[0,1,2,3,7,31,63,100,255,65535,1 << 32,(1 << 52)-1,1 << 52,MAX_SAFE-1,MAX_SAFE]
comparisons=0
max_nodes=max_depth=0
for kind in ('eq','lt','lte'):
    expr=lower(dict(kind=kind,left=left,right=right))
    nodes,depth=size_depth(expr)
    assert nodes <= 4096 and depth <= 32
    max_nodes,max_depth=max(max_nodes,nodes),max(max_depth,depth)
    for a in samples:
        for b in samples:
            expected={'eq':a==b,'lt':a<b,'lte':a<=b}[kind]
            assert evaluate(expr,dict(left=a,right=b)) is expected,(kind,a,b)
            comparisons+=1
    for constant in samples:
        expr=lower(dict(kind=kind,left=left,right=dict(kind='u64',value=constant)))
        for a in samples:
            assert evaluate(expr,dict(left=a)) is {'eq':a==constant,'lt':a<constant,'lte':a<=constant}[kind]
            comparisons+=1

booleans=0
for a in (False,True):
    for b in (False,True):
        state=dict(flag=a,other_flag=b)
        predicates=[
            (dict(kind='eq',left=dict(kind='state',field='flag'),right=dict(kind='state',field='other_flag')),a==b),
            (dict(kind='is_true',value=dict(kind='state',field='flag')),a),
            (dict(kind='not',value=dict(kind='is_true',value=dict(kind='state',field='flag'))),not a),
            (dict(kind='all',values=[dict(kind='is_true',value=dict(kind='state',field='flag')),dict(kind='is_true',value=dict(kind='state',field='other_flag'))]),a and b),
            (dict(kind='any',values=[dict(kind='is_true',value=dict(kind='state',field='flag')),dict(kind='is_true',value=dict(kind='state',field='other_flag'))]),a or b),
        ]
        for predicate,expected in predicates:
            assert evaluate(lower(predicate),state) is expected
            booleans+=1
print(json.dumps(dict(status='PASS',numeric_comparisons=comparisons,boolean_cases=booleans,max_flat_comparison_nodes=max_nodes,max_flat_comparison_depth=max_depth,proof='REFERENCE_MODEL_NOT_RUNTIME')))
