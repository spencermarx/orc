/* Orc mobile — Settings detail pages (Lifecycle, Usage & cost, Appearance) for desktop 1:1 parity */

function MHook({l,v,nl}){
  return (
    <div className="m-hookrow">
      <div className="hl">{l}{nl && <span className="hnl">natural language</span>}</div>
      <div className="hv">{v}</div>
    </div>
  );
}
function MGate({l,val}){
  return (
    <div className="m-gaterow">
      <span style={{fontSize:13}}>{l}</span>
      <span className="m-radio"><span className={"r"+(val==='ask'?' on':'')}><span className="rd"></span>ask</span><span className={"r"+(val==='auto'?' on':'')}><span className="rd"></span>auto</span></span>
    </div>
  );
}

/* ---------- Settings · Lifecycle ---------- */
function MLifecycle(){
  return (
    <div className="mscreen">
      <div className="m-top"><span className="m-back">{Ico.back}</span><span className="m-ttl">Lifecycle</span></div>
      <div className="m-scroll">
        <div className="m-pad">
          <div className="m-set-scope"><span className="l">Configuring</span><span className="pick">wrkbelt ▾</span></div>
          <div style={{fontSize:11,color:'var(--ink3)',lineHeight:1.5,marginBottom:6}}>Every phase runs on a natural-language hook — a slash command, plain prose, or both. Empty = sensible default.</div>

          <div className="m-sech" style={{margin:'14px 0 4px'}}>Plan</div>
          <MHook nl l="Planning tool" v="/openspec:proposal — API changes first"/>
          <MHook nl l="Involve me" v="when the plan touches core models"/>
          <MHook l="Architecture board" v="Lead Architect · Principal ×2 · Security · Data"/>

          <div className="m-sech" style={{margin:'14px 0 4px'}}>Decompose · Dispatch</div>
          <MHook nl l="Bead creation" v="One bead per task item in tasks.md"/>
          <MHook nl l="Assignment brief" v="Include the test command + criteria"/>
          <MGate l="Approve dispatch" val="ask"/>

          <div className="m-sech" style={{margin:'14px 0 4px'}}>Setup · Build · Review</div>
          <MHook nl l="Worktree setup" v="pnpm install. Copy .env from root."/>
          <MHook nl l="Dev review" v="/ocr:review — type safety & errors"/>
          <MGate l="Approve merge" val="auto"/>

          <div className="m-sech" style={{margin:'14px 0 4px'}}>Deliver</div>
          <MHook nl l="Delivery pipeline" v="Push branch, open PR → main, update Jira"/>
          <MHook nl l="Involve me" v="when the PR targets main"/>

          <div className="m-sech" style={{margin:'18px 0 4px'}}>Health · orchestrator-owned</div>
          <div style={{fontFamily:'var(--mono)',fontSize:11,color:'var(--ink2)',lineHeight:2}}>
            <div>Mark stalled after · <b style={{color:'var(--ink)'}}>15m</b></div>
            <div>Auto-restart after · <b style={{color:'var(--ink)'}}>30m</b></div>
            <div>Max workers · <b style={{color:'var(--ink)'}}>3</b></div>
          </div>
        </div>
      </div>
    </div>
  );
}

/* ---------- Settings · Usage & cost ---------- */
function MCap({name,sp,cap,pct,amber,note}){
  return (
    <div className="m-cap">
      <span className="cn">{name}</span>
      <div className="cmid">{note
        ? <span className="cnote">{note}</span>
        : <><div className="meter"><i className={amber?'amber':''} style={{width:pct+'%'}}></i></div><span className="sp">{sp}</span></>}</div>
      <span className="ccap">{cap?<><span style={{color:'var(--ink3)'}}>$</span>{cap}</>:'set cap'}</span>
    </div>
  );
}
function MUsageCost(){
  return (
    <div className="mscreen">
      <div className="m-top"><span className="m-back">{Ico.back}</span><span className="m-ttl">Usage &amp; cost</span><span className="grow"></span><span className="m-seg"><b className="on">$</b><b>tok</b></span></div>
      <div className="m-scroll">
        <div className="m-pad">
          <div className="m-sech" style={{margin:'0 0 8px'}}>Summary</div>
          <div className="m-ustats">
            <div className="m-ustat"><div className="l">Today</div><div className="n">$24</div><div className="s">1.2M tok</div></div>
            <div className="m-ustat"><div className="l">7 days</div><div className="n">$168</div><div className="s">9.4M tok</div></div>
            <div className="m-ustat"><div className="l">30 days</div><div className="n">$612</div><div className="s">38M tok</div></div>
          </div>

          <div className="m-sech" style={{margin:'16px 0 4px'}}>Budgets &amp; alerts</div>
          <div className="m-budgetrow"><div><div className="bl-t">Workspace monthly cap</div><div className="bl-d">Agents pause &amp; escalate at 100%</div></div><span className="m-money"><span className="mc">$</span>800</span></div>
          <div className="m-budgetrow"><div><div className="bl-t">Alert threshold</div><div className="bl-d">% of cap → Inbox notice</div></div><div className="m-slider"><div className="track"><div className="fill" style={{width:'80%'}}></div><div className="thumb" style={{left:'80%'}}></div></div><span className="sv">80%</span></div></div>

          <div className="m-sech" style={{margin:'16px 0 4px'}}>Per-project caps · this month</div>
          <MCap name="wrkbelt" sp="$320" cap="400" pct={80} amber/>
          <MCap name="mobile-app" sp="$96" cap="150" pct={64}/>
          <MCap name="api-gateway" cap="200" note="no telemetry · opencode"/>
          <MCap name="docs-site" cap="" note="no telemetry · gemini"/>

          <div style={{fontFamily:'var(--mono)',fontSize:10,color:'var(--ink3)',marginTop:12,lineHeight:1.6}}>Unit: dollars (global) · metered on claude · opencode/gemini have no telemetry</div>
        </div>
      </div>
    </div>
  );
}

/* ---------- Settings · Appearance ---------- */
function MAppearance(){
  return (
    <div className="mscreen">
      <div className="m-top"><span className="m-back">{Ico.back}</span><span className="m-ttl">Appearance</span></div>
      <div className="m-scroll">
        <div className="m-pad">
          <div className="m-sech" style={{margin:'0 0 6px'}}>Theme</div>
          <div className="m-gaterow"><span style={{fontSize:13}}>Color theme</span><span className="m-radio"><span className="r on"><span className="rd"></span>Dark</span><span className="r"><span className="rd"></span>Light · soon</span></span></div>

          <div className="m-sech" style={{margin:'16px 0 6px'}}>Labels</div>
          <div className="m-gaterow"><span style={{fontSize:13}}>Naming style</span><span className="m-radio"><span className="r on"><span className="rd"></span>Standard</span><span className="r"><span className="rd"></span>Fantastical</span></span></div>
          <div className="m-infonote"><span className="i">i</span><span>Fantastical swaps Orc's interface words for orc-themed ones. Labels only — your projects, statuses, paths and data never change.</span></div>
          <div className="m-labelmap">
            <div className="m-lm-head"><span>Standard</span><span>Fantastical</span></div>
            <div className="m-lm-row"><span>Hub</span><span>The Hall</span></div>
            <div className="m-lm-row"><span>Project</span><span>Territory</span></div>
            <div className="m-lm-row"><span>Goal · Captain</span><span>Campaign · Warchief</span></div>
            <div className="m-lm-row"><span>Workers</span><span>Warband</span></div>
          </div>
        </div>
      </div>
    </div>
  );
}

Object.assign(window,{MLifecycle,MUsageCost,MAppearance});
