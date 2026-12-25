@echo off
rem Daily pulls, run by the Task Scheduler task "Honing Forecast daily pulls": the private crate's, where
rem it exists, then the analytics uploads (pnpm pull-analytics).
rem Output appended to ignored\pull-daily.log.
cd /d "%~dp0.."
echo ==== %date% %time% >> ignored\pull-daily.log
if exist crates\market\package.json call pnpm private pull-market >> ignored\pull-daily.log 2>&1
call pnpm pull-analytics >> ignored\pull-daily.log 2>&1

