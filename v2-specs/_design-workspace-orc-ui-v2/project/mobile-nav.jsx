/* Orc mobile — shared atoms + tab-bar destination screens (Hub, Inbox, Project, Settings, Agent CLI) */

/* ---- Lucide-style icons ---- */
const Ico = {
  hub:   <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round"><rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/></svg>,
  inbox: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round"><path d="M22 12h-6l-2 3h-4l-2-3H2"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/></svg>,
  search:<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round"><circle cx="11" cy="11" r="7"/><path d="M21 21l-4.3-4.3"/></svg>,
  gear:  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>,
  back:  <svg viewBox="0 0 12 20" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round"><path d="M10 2L2 10l8 8"/></svg>,
  msg:   <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round"><path d="M21 11.5a8.38 8.38 0 0 1-8.5 8.5 8.5 8.5 0 0 1-3.8-.9L3 21l1.9-5.7a8.5 8.5 0 0 1-.9-3.8A8.38 8.38 0 0 1 12.5 3 8.38 8.38 0 0 1 21 11.5z"/></svg>,
  cli:   <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round"><path d="M4 17l6-6-6-6"/><path d="M12 19h8"/></svg>,
  flow:  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round"><circle cx="5" cy="6" r="2"/><circle cx="5" cy="18" r="2"/><circle cx="19" cy="12" r="2"/><path d="M7 6h6a4 4 0 0 1 4 4M7 18h6a4 4 0 0 0 4-4"/></svg>,
  coin:  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 7v10M9.5 9.5h3.5a1.5 1.5 0 0 1 0 3h-2a1.5 1.5 0 0 0 0 3H15"/></svg>,
  paint: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round"><circle cx="13.5" cy="6.5" r="2.5"/><circle cx="6.5" cy="11.5" r="2.5"/><circle cx="17" cy="13" r="2.5"/><path d="M12 2a10 10 0 1 0 0 20 2 2 0 0 0 2-2 2 2 0 0 1 2-2h1a4 4 0 0 0 4-4 10 10 0 0 0-9-10z"/></svg>,
};

function MTabBar({active}){
  const tabs=[['hub','Hub',Ico.hub],['inbox','Inbox',Ico.inbox],['search','Search',Ico.search],['settings','Settings',Ico.gear]];
  return (
    <div className="m-tabs">
      {tabs.map(([k,l,ic])=>(
        <div key={k} className={"m-tab"+(active===k?' on':'')}>
          {ic}{k==='inbox' && <span className="tbadge">3</span>}<span>{l}</span>
        </div>
      ))}
    </div>
  );
}

/* ---------- Hub ---------- */
function MHub(){
  return (
    <div className="mscreen">
      <div className="m-top"><span className="m-mark">◆</span><span className="m-ttl">orc</span><span className="grow"></span><span className="m-live"><span className="pulse"></span>4 live</span></div>
      <div className="m-scroll">
        <div className="m-pad">
          <div className="m-metrics">
            <div className="m-metric"><div className="lab">Needs you</div><div className="num amber"><span className="dot amber"></span>3</div><div className="sub">1 question · 1 plan</div></div>
            <div className="m-metric"><div className="lab">Stalled</div><div className="num red"><span className="dot red"></span>1</div><div className="sub">api-docs · 2h</div></div>
            <div className="m-metric"><div className="lab">Shipped</div><div className="num">5</div><div className="sub">this week · +2</div></div>
            <div className="m-metric"><div className="lab">Spend</div><div className="num">$24</div><div className="sub">today · ~$3/h</div></div>
          </div>
        </div>
        <div className="m-sech">Projects<span className="add">+</span></div>
        <div className="m-pad" style={{paddingTop:0}}>
          <div className="m-pcard">
            <div className="m-pcard-h"><span className="dot green"></span><span className="nm">wrkbelt</span><span className="m-posture">YOLO</span></div>
            <div className="m-pcard-path">~/code/wrkbelt · claude · 3 eng</div>
            <div className="m-attn"><span className="dot amber"></span>2 waiting on you — plan + delivery</div>
            <div className="m-goals">
              <div className="m-goal"><span className="dot blue"></span><span className="gb">auth-redesign</span><span className="gs blue">Reviewing</span></div>
              <div className="m-goal"><span className="dot red"></span><span className="gb">rate-limiting</span><span className="gs red">Blocked</span></div>
              <div className="m-goal"><span className="dot green"></span><span className="gb">session-timeout</span><span className="gs green">Building</span></div>
            </div>
            <div className="m-pcard-f"><span><b>3</b> active</span><span><b className="a">2</b> need you</span><span><b>0</b> stalled</span><span>$12 · 24h</span></div>
          </div>
          <div className="m-pcard">
            <div className="m-pcard-h"><span className="dot amber"></span><span className="nm">api-gateway</span><span className="m-posture">Interactive</span></div>
            <div className="m-pcard-path">~/code/api-gw · opencode · 2 eng</div>
            <div className="m-attn" style={{color:'var(--red)'}}><span className="dot red"></span>1 stalled — api-docs, 2h no progress</div>
            <div className="m-goals">
              <div className="m-goal"><span className="dot green"></span><span className="gb">gateway-auth</span><span className="gs green">Building</span></div>
              <div className="m-goal"><span className="dot red"></span><span className="gb">api-docs</span><span className="gs red">Stalled</span></div>
            </div>
            <div className="m-pcard-f"><span><b>2</b> active</span><span><b>1</b> need you</span><span><b className="r">1</b> stalled</span><span>$9 · 24h</span></div>
          </div>
          <div className="m-pcard recede">
            <div className="m-pcard-h"><span className="dot idle"></span><span className="nm">docs-site</span><span className="m-posture">Idle</span></div>
            <div className="m-pcard-path">~/code/docs · gemini · cost unavailable</div>
            <div className="m-pcard-f"><span><b>0</b> active</span><span>—</span></div>
          </div>
        </div>
      </div>
      <MTabBar active="hub"/>
    </div>
  );
}

/* ---------- Inbox (the mobile hero) ---------- */
function MInRow({ic,kind,kc,dec,ctx,loc,age,act,neutral,read}){
  return (
    <div className={"m-inrow"+(read?' read':'')}>
      <div className="lead"><span className={"ic "+kc}>{ic}</span><span className={"kind "+kc}>{kind}</span><span className="age">{age}</span></div>
      <div className="dec">{dec}</div>
      <div className="ctx">{ctx}</div>
      <div className="foot"><span className="loc">{loc}</span><span className={"go"+(neutral?' neutral':'')}>{act}</span></div>
    </div>
  );
}
function MInbox(){
  return (
    <div className="mscreen">
      <div className="m-top"><span className="m-ttl">Inbox</span><span className="grow"></span><span className="m-seg"><b className="on">Active 5</b><b>History</b></span></div>
      <div className="m-scroll">
        <div className="m-pad">
          <MInRow ic="◎" kind="PLAN REVIEW" kc="blue" dec="Plan ready — auth-redesign" ctx="Board reached consensus; 1 decision point flagged" loc="wrkbelt/auth-redesign" age="4m" act="Review"/>
          <MInRow ic="?" kind="QUESTION" kc="amber" dec="Should the new endpoint require auth?" ctx="rate-limiter-middleware can't resolve from plan" loc="wrkbelt/bd-c3d4" age="11m" act="Answer"/>
          <MInRow ic="⊘" kind="BLOCKED" kc="red" dec="Engineer blocked — missing API credentials" ctx="config-endpoint needs a STRIPE_KEY to proceed" loc="api-gw/bd-77a1" age="26m" act="Resolve"/>
          <MInRow ic="⚠" kind="ESCALATION" kc="red" dec="Review rounds exhausted — rate-limit-tests" ctx="3 rounds, reviewer still requesting changes" loc="wrkbelt/bd-9f02" age="38m" act="Resolve"/>
          <MInRow ic="⇧" kind="DELIVERY" kc="blue" dec="auth-redesign ready for delivery" ctx="all beads merged · goal review passed · PR → main" loc="wrkbelt/auth-redesign" age="1h" act="Review"/>
          <div className="m-indiv">Earlier · read but unresolved</div>
          <MInRow read neutral ic="?" kind="QUESTION" kc="amber" dec="Confirm pagination default page size" ctx="seen, not yet answered" loc="mobile/bd-21bd" age="2h" act="View"/>
        </div>
      </div>
      <MTabBar active="inbox"/>
    </div>
  );
}

/* ---------- Project ---------- */
function MProject(){
  return (
    <div className="mscreen">
      <div className="m-top"><span className="m-back">{Ico.back}</span><div style={{minWidth:0}}><div className="m-ttl">wrkbelt</div><div className="m-sub">claude · 3 eng · YOLO</div></div><span className="grow"></span><span className="m-act">{Ico.search}</span></div>
      <div className="m-scroll">
        <div className="m-sech">Active &amp; paused goals<span className="add">+</span></div>
        <div className="m-pad" style={{paddingTop:0}}>
          <div className="m-gcard">
            <div className="m-gcard-h"><span className="dot blue"></span><span className="br">feat/auth-redesign</span><span className="st gs blue">Reviewing</span></div>
            <div className="m-prog">{[1,1,1,1,1,1,0,0].map((v,i)=><i key={i} style={{background:v?'var(--blue)':'var(--stroke2)'}}/>)}</div>
            <div className="m-feed"><div><span className="c">✓</span> bd-a1b2 merged</div><div><span className="c">✓</span> goal review passed</div><div>awaiting delivery approval</div></div>
            <div className="m-gcard-f"><span><b>4</b> beads</span><span><b>0</b> live</span><span>$5</span><span>2h</span></div>
          </div>
          <div className="m-gcard alert">
            <div className="m-gcard-h"><span className="dot red"></span><span className="br">feat/rate-limiting</span><span className="st gs red">Blocked</span></div>
            <div className="m-prog">{[1,1,1,1,1,0,0,0].map((v,i)=><i key={i} style={{background:v?'var(--red)':'var(--stroke2)'}}/>)}</div>
            <div className="m-feed"><div><span className="a">!</span> bd-77a1 blocked — credentials</div><div>bd-9f02 review · round 3</div></div>
            <div className="m-gcard-f"><span><b>3</b> beads</span><span><b>1</b> live</span><span>$4</span><span>3h</span></div>
          </div>
          <div className="m-gcard">
            <div className="m-gcard-h"><span className="dot green"></span><span className="br">fix/session-timeout</span><span className="st gs green">Building</span></div>
            <div className="m-prog">{[1,1,1,1,1,0,0,0].map((v,i)=><i key={i} style={{background:v?'var(--green)':'var(--stroke2)'}}/>)}</div>
            <div className="m-feed"><div><span className="c">›</span> bd-3e9c implementing…</div><div><span className="c">✓</span> tests passing</div></div>
            <div className="m-gcard-f"><span><b>2</b> beads</span><span><b>1</b> live</span><span>$3</span><span>40m</span></div>
          </div>
          <div className="m-gcard recede">
            <div className="m-gcard-h"><span className="dot idle"></span><span className="br">task/api-docs</span><span className="st gs idle">Paused</span></div>
            <div className="m-feed"><div className="faint">paused by you · 2h ago</div></div>
            <div className="m-gcard-f"><span><b>1</b> bead</span><span><b>0</b> live</span><span>$1</span><span>2h</span></div>
          </div>
        </div>
      </div>
    </div>
  );
}

/* ---------- Settings list ---------- */
function MSettings(){
  return (
    <div className="mscreen">
      <div className="m-top"><span className="m-ttl">Settings</span><span className="grow"></span></div>
      <div className="m-scroll">
        <div className="m-pad">
          <div className="m-set-scope"><span className="l">Configuring</span><span className="pick">wrkbelt ▾</span></div>
          <div className="m-setrow"><span className="ico">{Ico.cli}</span><div className="l"><div className="lt">Agent CLI</div><div className="ld">Harness · autonomy &amp; permissions</div></div><span className="cv">›</span></div>
          <div className="m-setrow"><span className="ico">{Ico.flow}</span><div className="l"><div className="lt">Lifecycle</div><div className="ld">Per-phase natural-language hooks</div></div><span className="cv">›</span></div>
          <div className="m-setrow"><span className="ico">{Ico.coin}</span><div className="l"><div className="lt">Usage &amp; cost</div><div className="ld">Budgets, caps &amp; spend</div></div><span className="cv">›</span></div>
          <div className="m-setrow"><span className="ico">{Ico.paint}</span><div className="l"><div className="lt">Appearance</div><div className="ld">Theme &amp; naming</div></div><span className="cv">›</span></div>
        </div>
      </div>
      <MTabBar active="settings"/>
    </div>
  );
}

/* ---------- Settings · Agent CLI (pushed detail) ---------- */
function MAgentCLI(){
  return (
    <div className="mscreen">
      <div className="m-top"><span className="m-back">{Ico.back}</span><span className="m-ttl">Agent CLI</span></div>
      <div className="m-scroll">
        <div className="m-pad">
          <div className="m-set-scope"><span className="l">Configuring</span><span className="pick">Root defaults ▾</span></div>
          <div className="m-sech" style={{margin:'4px 0 8px'}}>Default harness</div>
          <div className="m-harness"><b className="on">claude</b><b>opencode</b><b>codex</b><b>gemini</b></div>
          <div className="m-sech" style={{margin:'18px 0 6px'}}>Per-project override</div>
          {[['wrkbelt','inherit · claude'],['api-gateway','opencode · overridden'],['mobile-app','inherit · claude'],['docs-site','gemini · overridden']].map(([p,v])=>(
            <div className="m-hookrow" key={p} style={{display:'flex',alignItems:'center',justifyContent:'space-between'}}><span style={{fontSize:13}}>{p}</span><span className="hv" style={{margin:0}}>{v}</span></div>
          ))}
          <div className="m-sech" style={{margin:'18px 0 8px'}}>Autonomy &amp; permissions</div>
          <div className="m-setrow" style={{marginBottom:7}}><div className="l"><div className="lt">YOLO — full autonomy</div><div className="ld">Launches agents with the harness auto-accept flag &amp; skips Orc's gates.</div></div><span className="m-toggle"><i></i></span></div>
          <div style={{fontFamily:'var(--mono)',fontSize:10,color:'var(--ink3)',lineHeight:1.8,padding:'2px 2px'}}>
            <div>claude · --dangerously-skip-permissions</div>
            <div>gemini · --yolo</div>
            <div>opencode · file-based permissions</div>
          </div>
          <div style={{fontSize:11,color:'var(--ink3)',marginTop:10,lineHeight:1.5}}>The hard safety net always escalates — blocked · max review rounds · unresolved conflict · escalation.</div>
        </div>
      </div>
    </div>
  );
}

Object.assign(window,{Ico,MTabBar,MHub,MInbox,MProject,MSettings,MAgentCLI});
