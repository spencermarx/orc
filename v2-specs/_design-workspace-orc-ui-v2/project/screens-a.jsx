/* Survey screens: Home (root-orc), Inbox (queue), Project (project-orc) */

function ProjCard({sc,name,posture,pclass,path,attn,goals,foot,recede}){
  return (
    <div className={"pcard"+(recede?' recede':'')}>
      <div className="pcard-head"><div className="t"><span className={"dot "+sc}></span>{name}</div><span className={"posture "+(pclass||'')}>{posture}</span></div>
      <div className="pcard-path">{path}</div>
      {attn && <div className="pcard-attn"><span className="dot amber"></span>{attn}</div>}
      {goals.length>0
        ? <div className="pcard-goals">{goals.map((g,i)=>(
            <div className="pg" key={i}><span className={"dot "+g.sc}></span><span className="b">{g.b}</span><span className={"st lab "+g.sc}>{g.st}</span></div>
          ))}</div>
        : <div className="pcard-empty">No active goals</div>}
      <div className="pcard-foot">{foot.map((f,i)=><span key={i}>{f}</span>)}</div>
    </div>
  );
}
function HomeDock(){
  return (
    <WFDock who="Root-orc"
      composer={<WFComposer status="Root-orc is live — message will be queued" btn="Queue"/>}>
      <div className="turn live">3 projects active. wrkbelt has a plan review waiting on you.</div>
      <div className="turn you"><span className="role">You · took over</span>pause the api-gateway goals for now</div>
      <div className="turn live"><span className="mono" style={{color:'var(--green)'}}>✓</span> paused 2 goals on api-gateway</div>
    </WFDock>
  );
}
function HomeBody(){
  return (
      <div className="page">
        <div className="phead">
          <div><div className="ptitle">Everything</div><div className="psub">Root-orc · 3 projects · 7 goals live</div></div>
          <div className="action">+ New project</div>
        </div>

        <div className="metrics">
          <div className="metric"><div className="lab">Needs you</div><div className="num amber"><span className="dot amber"></span>3</div><div className="sub">1 question · 1 plan · 1 delivery</div></div>
          <div className="metric"><div className="lab">Stalled</div><div className="num red"><span className="dot red"></span>1</div><div className="sub">api-docs · 2h no progress</div></div>
          <div className="metric"><div className="lab">Shipped</div><div className="num">5</div><div className="sub">this week · +2 vs last</div></div>
          <div className="metric"><div className="lab">Spend</div><div className="num">$24</div><div className="sub">today · 1.2M tok · ~$3/h</div></div>
        </div>

        <div className="bento projects" style={{flex:1}}>
          <ProjCard sc="green" name="wrkbelt" posture="YOLO" pclass="yolo" path="~/code/wrkbelt · claude · 3 eng"
            attn="2 waiting on you — plan review + delivery"
            goals={[{sc:'blue',b:'auth-redesign',st:'Reviewing'},{sc:'red',b:'rate-limiting',st:'Blocked'},{sc:'green',b:'session-timeout',st:'Building'}]}
            foot={[<><b>3</b> active</>, <><b className="a">2</b> need you</>, <><b>0</b> stalled</>, <span>$12 · 24h</span>]}/>
          <ProjCard sc="amber" name="api-gateway" posture="Interactive" path="~/code/api-gw · opencode · 2 eng"
            attn="1 stalled — api-docs, 2h no progress"
            goals={[{sc:'green',b:'gateway-auth',st:'Building'},{sc:'red',b:'api-docs',st:'Stalled'}]}
            foot={[<><b>2</b> active</>, <><b>1</b> need you</>, <><b className="r">1</b> stalled</>, <span>$9 · 24h</span>]}/>
          <ProjCard sc="green" name="mobile-app" posture="YOLO" pclass="yolo" path="~/code/mobile · claude · 1 eng"
            goals={[{sc:'green',b:'push-notifs',st:'Building'}]}
            foot={[<><b>1</b> active</>, <><b>0</b> need you</>, <><b>0</b> stalled</>, <span>$3 · 24h</span>]}/>
          <ProjCard sc="idle" name="docs-site" posture="Idle" recede path="~/code/docs · gemini · cost unavailable"
            goals={[]}
            foot={[<><b>0</b> active</>, <span>—</span>]}/>
        </div>
      </div>
  );
}
function ScHome(){
  return <WFShell active="home" crumbs={[{label:'◆ orc',here:true}]} side={{dest:'hub'}} dock={<HomeDock/>}><HomeBody/></WFShell>;
}

function InRow({ic,kind,kc,dec,ctx,loc,age,act,ac,read}){
  return (
    <div className={"inrow"+(read?' read':'')}>
      <span className={"in-lead "+kc}><span className="in-ic">{ic}</span><span className="in-kind">{kind}</span></span>
      <div className="in-main">
        <div className="in-title">{dec}</div>
        <div className="in-ctx">{ctx}</div>
      </div>
      <div className="in-right">
        <span className="in-meta">{loc} · {age}</span>
        <span className={"in-act"+(ac?' go':'')}>{act}</span>
      </div>
    </div>
  );
}

function ScInbox(){
  return (
    <WFShell active="inbox" crumbs={[{label:'◆ orc'},{label:'inbox',here:true}]} side={{dest:'inbox'}}>
      <div className="page">
        <div className="phead">
          <div><div className="ptitle">Inbox</div><div className="psub">5 active · live queue (auto-clears when resolved)</div></div>
        </div>
        <div className="tabs">
          <span className="tab on">Active <span className="ct">5</span></span>
          <span className="tab">History <span className="ct">resolved</span></span>
        </div>
        <div className="filters">
          <span className="chip on">All types</span>
          <span className="chip">Question</span>
          <span className="chip">Blocked</span>
          <span className="chip">Plan</span>
          <span className="chip">Review</span>
          <span className="chip">Delivery</span>
          <span className="chip" style={{marginLeft:'auto'}}>All projects ⌄</span>
        </div>
        <div style={{flex:1,overflow:'hidden'}}>
          <InRow ic="◎" kind="PLAN REVIEW" kc="blue" dec="Plan ready — auth-redesign" ctx="Board reached consensus; 1 decision point flagged" loc="wrkbelt/auth-redesign" age="4m" act="Review" ac/>
          <InRow ic="?" kind="QUESTION" kc="amber" dec="Should the new endpoint require auth?" ctx="rate-limiter-middleware engineer can't resolve from plan" loc="wrkbelt/bd-c3d4" age="11m" act="Answer" ac/>
          <InRow ic="⊘" kind="BLOCKED" kc="red" dec="Engineer blocked — missing API credentials" ctx="config-endpoint needs a STRIPE_KEY to proceed" loc="api-gw/bd-77a1" age="26m" act="Resolve" ac/>
          <InRow ic="⚠" kind="ESCALATION" kc="red" dec="Review rounds exhausted — rate-limit-tests" ctx="3 rounds, reviewer still requesting changes" loc="wrkbelt/bd-9f02" age="38m" act="Resolve" ac/>
          <InRow ic="⇧" kind="DELIVERY" kc="blue" dec="auth-redesign ready for delivery approval" ctx="all beads merged · goal review passed · PR → main" loc="wrkbelt/auth-redesign" age="1h" act="Review" ac/>
          <div className="in-div">Earlier · read but unresolved</div>
          <InRow read ic="?" kind="QUESTION" kc="amber" dec="Confirm pagination default page size" ctx="seen, not yet answered" loc="mobile/bd-21bd" age="2h" act="View"/>
        </div>
      </div>
    </WFShell>
  );
}

function GoalCard({type,branch,state,sc,done,color,feed,foot,recede,alert}){
  return (
    <div className={"card"+(recede?' recede':'')+(alert?' alert':'')}>
      <div className="card-head">
        <div className="t"><span className={"dot "+sc}></span><span className="mono" style={{fontWeight:500}}>{branch}</span></div>
        <div className="card-head-st"><span className={"lab "+sc} style={{fontSize:11.5}}>{state}</span></div>
      </div>
      <div className="card-body">
        <div className="path">{type}</div>
        <Prog done={done} total={8} color={color}/>
        <div className="feed" style={{marginTop:9}}>{feed}</div>
      </div>
      <div className="card-foot">{foot.map((f,i)=><span key={i}>{f}</span>)}</div>
    </div>
  );
}

function ScProject(){
  const dock = (
    <WFDock who="Project-orc"
      composer={<WFComposer status="Project-orc is live — message will be queued" btn="Queue"/>}>
      <div className="turn live">auth-redesign is ready to deliver. rate-limiting has 1 stalled bead.</div>
      <div className="turn you"><span className="role">You · took over</span>ship auth-redesign, target main</div>
      <div className="turn live">routing to goal-orc · awaiting your delivery approval</div>
    </WFDock>
  );
  return (
    <WFShell active="home" crumbs={[{label:'◆ orc'},{label:'wrkbelt',here:true}]} dock={dock}>
      <div className="page">
        <div className="phead">
          <div>
            <div className="ptitle">wrkbelt</div>
            <div className="psub">~/code/wrkbelt · claude · 3 engineers</div>
          </div>
          <div style={{display:'flex',alignItems:'center',gap:10}}>
            <span className="posture yolo">YOLO</span>
            <span className="mono faint" style={{fontSize:11}}>24h $12 · 640k tok</span>
            <span className="action">+ New goal</span>
          </div>
        </div>

        <div className="panel" style={{padding:'0'}}>
          <div className="panel-h">Active &amp; Paused Goals</div>
          <div className="bento" style={{padding:12}}>
            <GoalCard branch="feat/auth-redesign" sc="blue" state="Reviewing" type="Feature" done={6} color="var(--blue)"
              feed={<><div><span className="c">✓</span> bd-a1b2 merged</div><div><span className="c">✓</span> goal review passed</div><div>awaiting delivery approval</div></>}
              foot={["4 beads","0 live","$5","2h"]}/>
            <GoalCard branch="feat/rate-limiting" sc="red" state="Blocked" type="Feature" done={5} color="var(--red)" alert
              feed={<><div><span className="a">!</span> bd-77a1 blocked — credentials</div><div>bd-9f02 review · round 3</div><div className="faint">bd-c3d4 question pending</div></>}
              foot={["3 beads","1 live","$4","3h"]}/>
            <GoalCard branch="fix/session-timeout" sc="green" state="Building" type="Bug fix" done={5} color="var(--green)"
              feed={<><div><span className="c">›</span> bd-3e9c implementing…</div><div><span className="c">✓</span> tests passing</div></>}
              foot={["2 beads","1 live","$3","40m"]}/>
            <GoalCard branch="task/api-docs" sc="idle" state="Paused" type="Task" done={2} color="var(--ink4)" recede
              feed={<><div className="faint">paused by you · 2h ago</div></>}
              foot={["1 bead","0 live","$1","2h"]}/>
          </div>
        </div>

        <div className="panel" style={{flex:1,overflow:'hidden'}}>
          <div className="panel-h">Goal History</div>
          <div style={{padding:'2px 12px 12px'}}>
            <table className="tbl">
              <thead><tr><th>Type</th><th>Goal</th><th>Result</th><th>Cost</th><th>When</th></tr></thead>
              <tbody>
                <tr><td>Feature</td><td>add-webhooks</td><td className="mono" style={{color:'var(--green)'}}>merged · PR#412</td><td className="mono">$18</td><td>yesterday</td></tr>
                <tr><td>Bug fix</td><td>fix-oauth-refresh</td><td className="mono" style={{color:'var(--green)'}}>merged · PR#408</td><td className="mono">$6</td><td>2d ago</td></tr>
                <tr><td>Task</td><td>migrate-eslint</td><td className="mono faint">abandoned</td><td className="mono">$2</td><td>4d ago</td></tr>
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </WFShell>
  );
}

Object.assign(window,{ScHome,ScInbox,ScProject,HomeBody,HomeDock});
