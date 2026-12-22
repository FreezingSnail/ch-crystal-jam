#include "machine.h"
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
static ChgMachine m;
int main(int argc,char** argv){
    assert(argc==3);
    int n=atoi(argv[2]);
    FILE *f=fopen(argv[1],"rb");
    assert(f && n>0);
    chg_init(&m);
    size_t len=fread(m.flash+CHG_APP_START,1,CHG_FLASH_SIZE-CHG_APP_START,f);
    assert(len>0 && feof(f));
    fclose(f);
    unsigned max=0, total=0;
    for(int i=0;i<n;i++){
        chg_reset(&m,true);
        m.cpu.x[1]=0x2000; // controlled return address
        m.cpu.x[2]=CHG_RAM_BASE+CHG_RAM_SIZE;
        m.cpu.x[10]=i;
        uint64_t start=m.cycles;
        while(m.cpu.pc!=0x2000 && m.cycles-start<CHG_HCLK/10)
            chg_run(&m,m.cycles+1);
        assert(m.cpu.pc==0x2000 && m.cpu.x[10]>0 && m.cpu.x[10]<=900);
        unsigned elapsed=m.cycles-start;
        total+=elapsed;
        if(elapsed>max)max=elapsed;
    }
    printf("%s %d records, avg %.1f us, max %.1f us\n",argv[1],n,
        (double)total*1e6/CHG_HCLK/n,(double)max*1e6/CHG_HCLK);
}
