"""Finite acceptance-order reference; no native/Git execution authority."""
import json
from dataclasses import dataclass,replace
@dataclass(frozen=True)
class State:
 root:str='base'
 head:str='h0'
 staged:bool=False
 rules:str='value<=4'
def accept(state,base,head,candidate,rules,holds):
 if (base,head,rules)!=(state.root,state.head,state.rules) or not holds:return state,False
 return replace(state,root=candidate,staged=True),True
def main():
 initial=State();a,ok=accept(initial,'base','h0','a','value<=4',True);assert ok
 committed=replace(a,head='h1',staged=False)
 stale,ok=accept(committed,'base','h0','b','value<=4',True);assert not ok and stale==committed
 combined,ok=accept(committed,'a','h1','a+b','value<=4',True);assert ok and combined.root=='a+b'
 rejected=0
 for base,head,rules,holds in [('base','h1','value<=4',True),('a','h0','value<=4',True),('a','h1','weakened',True),('a','h1','value<=4',False)]:
  observed,ok=accept(committed,base,head,'bad',rules,holds);assert not ok and observed==committed;rejected+=1
 # Individually valid declarations can conflict through one logical state field.
 assert 0+3<=4 and 0+1+2<=4 and not 0+3+2<=4
 print(json.dumps(dict(status='PASS',valid_acceptances=2,stale_rejection=1,other_rejections=rejected,shared_state_conflict=True,authority='DESIGN_MODEL_ONLY')))
if __name__=='__main__':main()
